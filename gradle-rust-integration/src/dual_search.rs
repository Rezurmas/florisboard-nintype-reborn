// ============================================================================
// dual_search.rs - Asynchroniczne wyszukiwanie słów dla dwóch palców
// ============================================================================
//
// Ten moduł zarządza dwoma niezależnymi procesami wyszukiwania słów:
// - PointerID 0: główny palec (lewy)
// - PointerID 1: pomocniczy palec (prawy)
//
// Gdy jeden palec kończy gest, wyszukiwanie uruchamiane jest asynchronicznie
// w puli wątków (Rayon), podczas gdy drugi palec może kontynuować pisanie.
//
// ============================================================================

/// ============================================================================
/// # Architektura Dual-Finger Search
/// ============================================================================
///
/// ## Problem
///
/// W klawiaturze Nintype użytkownik może pisać dwoma palcami jednocześnie.
/// Gdy jeden palec kończy gest, musimy:
/// 1. Uruchomić wyszukiwanie słów (może trwać 5-50ms)
/// 2. NIE blokować głównego wątku (UI musi być 60 FPS)
/// 3. Kontynuować zbieranie punktów od drugiego palca
///
/// ## Rozwiązanie: Thread Pool + Channels
///
/// ```text
/// ┌─────────────────────────────────────────────────────────────────────┐
/// │                        MAIN THREAD (UI)                             │
/// │                                                                     │
/// │   Touch Events ──────┬─────────────────────────────────────────────│
/// │                      │                                              │
/// │              ┌───────▼───────┐                                      │
/// │              │DualSearchMgr  │                                      │
/// │              │               │                                      │
/// │              │ finger0_buf[] │──── gesture complete ────────┐       │
/// │              │ finger1_buf[] │                              │       │
/// │              └───────────────┘                              │       │
/// │                      │                                      │       │
/// └──────────────────────│──────────────────────────────────────│───────┘
///                        │                                      │
///                        │ poll results                         │ spawn
///                        │                                      ▼
/// ┌──────────────────────│────────────────────────────────────────────────┐
/// │                      │            RAYON THREAD POOL                   │
/// │                      │                                                │
/// │  ┌────────────────┐  │  ┌────────────────┐  ┌────────────────┐        │
/// │  │   Worker 1     │  │  │   Worker 2     │  │   Worker N     │        │
/// │  │ (word search)  │◀─┘  │ (word search)  │  │ (word search)  │        │
/// │  └───────┬────────┘     └───────┬────────┘  └───────┬────────┘        │
/// │          │                      │                   │                 │
/// │          └──────────────────────┼───────────────────┘                 │
/// │                                 │                                     │
/// │                                 ▼                                     │
/// │                      ┌──────────────────┐                             │
/// │                      │  Result Channel  │──────────────────────────▶  │
/// │                      └──────────────────┘        results to UI        │
/// └───────────────────────────────────────────────────────────────────────┘
/// ```
///
/// ## Dlaczego Rayon?
///
/// Rayon to crate do data parallelism z:
/// - Work-stealing thread pool (automatyczne load balancing)
/// - Zero-overhead abstractions
/// - Bezpieczne API (brak data races)
///
/// ## Dlaczego Crossbeam Channel?
///
/// `std::sync::mpsc` jest wolniejszy i ma ograniczone API.
/// Crossbeam oferuje:
/// - Lock-free MPMC (multi-producer, multi-consumer)
/// - `try_recv()` bez blokowania
/// - Bounded channels dla back-pressure
///
// ============================================================================

use std::sync::{Arc, RwLock};
use std::time::Instant;
use crossbeam_channel::{Sender, Receiver, bounded, TryRecvError};
use rayon::prelude::*;

use crate::types::TouchPoint;
use crate::resample::Point2D;
use crate::scoring::{WordScore, ScoringConfig, score_candidates};

/// Maksymalna liczba palców obsługiwanych jednocześnie.
pub const MAX_FINGERS: usize = 2;

/// Rozmiar bufora kanału wyników.
const RESULT_CHANNEL_CAPACITY: usize = 8;

/// Stan pojedynczego palca.
#[derive(Debug, Clone)]
pub struct FingerState {
    /// ID wskaźnika (0 lub 1)
    #[allow(dead_code)]
    pub pointer_id: i32,
    /// Bufor punktów dotyku
    pub points: Vec<TouchPoint>,
    /// Czas rozpoczęcia gestu
    pub start_time: Option<Instant>,
    /// Czy gest jest aktywny (palec dotyka ekranu)
    pub is_active: bool,
    /// Czy wyszukiwanie jest w toku dla tego palca
    pub search_pending: bool,
}

impl FingerState {
    pub fn new(pointer_id: i32) -> Self {
        Self {
            pointer_id,
            points: Vec::with_capacity(256),
            start_time: None,
            is_active: false,
            search_pending: false,
        }
    }
    
    /// Resetuje stan palca.
    pub fn reset(&mut self) {
        self.points.clear();
        self.start_time = None;
        self.is_active = false;
        self.search_pending = false;
    }
    
    /// Rozpoczyna nowy gest.
    pub fn start_gesture(&mut self, point: TouchPoint) {
        self.reset();
        self.points.push(point);
        self.start_time = Some(Instant::now());
        self.is_active = true;
    }
    
    /// Dodaje punkt do gestu.
    pub fn add_point(&mut self, point: TouchPoint) {
        if self.is_active {
            self.points.push(point);
        }
    }
    
    /// Kończy gest.
    pub fn end_gesture(&mut self, final_point: TouchPoint) {
        self.points.push(final_point);
        self.is_active = false;
    }
    
    /// Czas trwania gestu w milisekundach.
    pub fn duration_ms(&self) -> u64 {
        self.start_time
            .map(|t| t.elapsed().as_millis() as u64)
            .unwrap_or(0)
    }
}

/// Wynik wyszukiwania słów dla jednego palca.
#[derive(Debug, Clone)]
pub struct SearchResult {
    /// ID palca który wykonał gest
    pub pointer_id: i32,
    /// Znalezione słowa z wynikami
    pub candidates: Vec<WordScore>,
    /// Czas wyszukiwania w mikrosekundach
    pub search_time_us: u64,
    /// Timestamp kiedy wynik został wygenerowany
    pub timestamp: Instant,
}

/// Kontekst wyszukiwania przekazywany do wątku roboczego.
#[derive(Clone)]
pub struct SearchContext {
    /// Punkty gestu (skopiowane z bufora)
    pub points: Vec<Point2D>,
    /// ID palca
    pub pointer_id: i32,
    /// Szacowana długość słowa
    pub estimated_word_length: f32,
    /// Konfiguracja scoringu
    pub scoring_config: ScoringConfig,
}

/// Typ funkcji wyszukującej słowa.
/// 
/// Przyjmuje kontekst i zwraca listę kandydatów.
/// Jest wywoływana w wątku roboczym Rayon.
pub type SearchFn = Box<dyn Fn(&SearchContext) -> Vec<(&'static str, f32, u32)> + Send + Sync>;

/// Menedżer asynchronicznego wyszukiwania dla dwóch palców.
///
/// # Użycie
///
/// ```rust
/// let manager = DualSearchManager::new(search_function);
///
/// // W głównym wątku (UI thread)
/// manager.on_touch_down(0, point);
/// manager.on_touch_move(0, point);
/// manager.on_touch_up(0, point);  // Uruchamia async search
///
/// // Sprawdź wyniki (non-blocking)
/// while let Some(result) = manager.poll_result() {
///     display_suggestions(&result.candidates);
/// }
/// ```
pub struct DualSearchManager {
    /// Stan każdego palca (pub(crate) dla dostępu z JNI)
    pub(crate) fingers: Arc<RwLock<[FingerState; MAX_FINGERS]>>,
    
    /// Kanał do wysyłania wyników z wątków roboczych
    result_sender: Sender<SearchResult>,
    
    /// Kanał do odbierania wyników w głównym wątku
    result_receiver: Receiver<SearchResult>,
    
    /// Konfiguracja scoringu
    scoring_config: ScoringConfig,
    
    /// Liczba aktywnych wyszukiwań
    active_searches: Arc<std::sync::atomic::AtomicUsize>,
}

impl DualSearchManager {
    /// Tworzy nowego menedżera.
    pub fn new() -> Self {
        let (sender, receiver) = bounded(RESULT_CHANNEL_CAPACITY);
        
        Self {
            fingers: Arc::new(RwLock::new([
                FingerState::new(0),
                FingerState::new(1),
            ])),
            result_sender: sender,
            result_receiver: receiver,
            scoring_config: ScoringConfig::default(),
            active_searches: Arc::new(std::sync::atomic::AtomicUsize::new(0)),
        }
    }
    
    /// Tworzy menedżera z niestandardową konfiguracją.
    pub fn with_config(scoring_config: ScoringConfig) -> Self {
        let mut manager = Self::new();
        manager.scoring_config = scoring_config;
        manager
    }
    
    /// Obsługuje zdarzenie TOUCH_DOWN.
    pub fn on_touch_down(&self, pointer_id: i32, point: TouchPoint) {
        if let Ok(mut fingers) = self.fingers.write() {
            let idx = (pointer_id as usize) % MAX_FINGERS;
            fingers[idx].start_gesture(point);
            
            log::debug!(
                "Finger {} started gesture at ({:.1}, {:.1})",
                pointer_id, point.x, point.y
            );
        }
    }
    
    /// Obsługuje zdarzenie TOUCH_MOVE.
    pub fn on_touch_move(&self, pointer_id: i32, point: TouchPoint) {
        if let Ok(mut fingers) = self.fingers.write() {
            let idx = (pointer_id as usize) % MAX_FINGERS;
            fingers[idx].add_point(point);
        }
    }
    
    /// Obsługuje zdarzenie TOUCH_UP.
    ///
    /// Uruchamia asynchroniczne wyszukiwanie słów w puli wątków Rayon.
    pub fn on_touch_up(&self, pointer_id: i32, point: TouchPoint) {
        let idx = (pointer_id as usize) % MAX_FINGERS;
        
        // Skopiuj dane gestu przed zwolnieniem locka
        let search_context = {
            let mut fingers = match self.fingers.write() {
                Ok(f) => f,
                Err(_) => return,
            };
            
            fingers[idx].end_gesture(point);
            
            // Minimalna liczba punktów dla wyszukiwania
            if fingers[idx].points.len() < 5 {
                log::debug!("Gesture too short ({} points), skipping search", 
                    fingers[idx].points.len());
                return;
            }
            
            // Kopiuj punkty do kontekstu
            let points: Vec<Point2D> = fingers[idx].points.iter()
                .map(|p| Point2D::new(p.x, p.y))
                .collect();
            
            // Szacuj długość słowa z długości trajektorii
            let path_length: f32 = points.windows(2)
                .map(|w| w[0].distance_to(&w[1]))
                .sum();
            let estimated_length = (path_length / 60.0).max(2.0).min(20.0);
            
            fingers[idx].search_pending = true;
            
            SearchContext {
                points,
                pointer_id,
                estimated_word_length: estimated_length,
                scoring_config: self.scoring_config.clone(),
            }
        };
        
        // Uruchom wyszukiwanie w puli wątków Rayon
        let sender = self.result_sender.clone();
        let active_searches = Arc::clone(&self.active_searches);
        let points_count = search_context.points.len();
        let search_pointer_id = search_context.pointer_id;
        
        active_searches.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        
        rayon::spawn(move || {
            let start_time = Instant::now();
            
            // Symulacja wyszukiwania słów
            // W produkcji: wywołaj DTW matching + dictionary lookup
            let candidates = Self::perform_search(&search_context);
            
            let search_time_us = start_time.elapsed().as_micros() as u64;
            
            let result = SearchResult {
                pointer_id: search_context.pointer_id,
                candidates,
                search_time_us,
                timestamp: Instant::now(),
            };
            
            // Wyślij wynik do głównego wątku
            if let Err(e) = sender.send(result) {
                log::error!("Failed to send search result: {}", e);
            }
            
            active_searches.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
            
            log::debug!(
                "Search for finger {} completed in {}μs",
                search_context.pointer_id, search_time_us
            );
        });
        
        log::info!(
            "Spawned async search for finger {} ({} points)",
            search_pointer_id, 
            points_count
        );
    }
    
    /// Wykonuje wyszukiwanie słów (wywoływane w wątku roboczym).
    fn perform_search(ctx: &SearchContext) -> Vec<WordScore> {
        // TODO: Integracja z DTW i prawdziwym słownikiem
        // Na razie: przykładowi kandydaci dla demonstracji
        
        let mock_candidates = vec![
            ("hello", 30.0_f32, 5000_u32),
            ("help", 40.0, 3000),
            ("world", 50.0, 4000),
            ("word", 35.0, 2500),
            ("work", 45.0, 6000),
        ];
        
        score_candidates(
            &mock_candidates,
            ctx.estimated_word_length,
            10000,
            &ctx.scoring_config,
        )
    }
    
    /// Odpytuje o wynik (non-blocking).
    ///
    /// Wywołuj w głównym wątku aby odebrać wyniki bez blokowania.
    ///
    /// # Zwraca
    ///
    /// - `Some(result)` jeśli wynik jest dostępny
    /// - `None` jeśli brak wyników
    pub fn poll_result(&self) -> Option<SearchResult> {
        match self.result_receiver.try_recv() {
            Ok(result) => {
                // Oznacz że wyszukiwanie zakończone
                if let Ok(mut fingers) = self.fingers.write() {
                    let idx = (result.pointer_id as usize) % MAX_FINGERS;
                    fingers[idx].search_pending = false;
                }
                Some(result)
            }
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => {
                log::error!("Result channel disconnected!");
                None
            }
        }
    }
    
    /// Sprawdza czy są aktywne wyszukiwania.
    pub fn has_pending_searches(&self) -> bool {
        self.active_searches.load(std::sync::atomic::Ordering::SeqCst) > 0
    }
    
    /// Zwraca liczbę aktywnych wyszukiwań.
    pub fn pending_search_count(&self) -> usize {
        self.active_searches.load(std::sync::atomic::Ordering::SeqCst)
    }
    
    /// Sprawdza czy palec jest aktywny.
    pub fn is_finger_active(&self, pointer_id: i32) -> bool {
        if let Ok(fingers) = self.fingers.read() {
            let idx = (pointer_id as usize) % MAX_FINGERS;
            fingers[idx].is_active
        } else {
            false
        }
    }
    
    /// Zwraca liczbę punktów w buforze palca.
    pub fn finger_point_count(&self, pointer_id: i32) -> usize {
        if let Ok(fingers) = self.fingers.read() {
            let idx = (pointer_id as usize) % MAX_FINGERS;
            fingers[idx].points.len()
        } else {
            0
        }
    }
    
    /// Resetuje stan wszystkich palców.
    pub fn reset(&self) {
        if let Ok(mut fingers) = self.fingers.write() {
            for finger in fingers.iter_mut() {
                finger.reset();
            }
        }
    }
}

impl Default for DualSearchManager {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// TESTY
// ============================================================================
#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;
    use std::time::Duration;

    fn make_point(id: i32, x: f32, y: f32) -> TouchPoint {
        TouchPoint::new(id, x, y, 0)
    }

    #[test]
    fn test_finger_state_lifecycle() {
        let mut finger = FingerState::new(0);
        
        assert!(!finger.is_active);
        assert!(finger.points.is_empty());
        
        finger.start_gesture(make_point(0, 100.0, 100.0));
        assert!(finger.is_active);
        assert_eq!(finger.points.len(), 1);
        
        finger.add_point(make_point(0, 150.0, 100.0));
        finger.add_point(make_point(0, 200.0, 100.0));
        assert_eq!(finger.points.len(), 3);
        
        finger.end_gesture(make_point(0, 250.0, 100.0));
        assert!(!finger.is_active);
        assert_eq!(finger.points.len(), 4);
    }

    #[test]
    fn test_dual_search_manager_creation() {
        let manager = DualSearchManager::new();
        
        assert!(!manager.has_pending_searches());
        assert!(!manager.is_finger_active(0));
        assert!(!manager.is_finger_active(1));
    }

    #[test]
    fn test_touch_events() {
        let manager = DualSearchManager::new();
        
        // Finger 0 starts
        manager.on_touch_down(0, make_point(0, 100.0, 100.0));
        assert!(manager.is_finger_active(0));
        
        // Finger 1 starts (while 0 is active)
        manager.on_touch_down(1, make_point(1, 400.0, 100.0));
        assert!(manager.is_finger_active(0));
        assert!(manager.is_finger_active(1));
        
        // Add points
        for i in 1..10 {
            manager.on_touch_move(0, make_point(0, 100.0 + i as f32 * 20.0, 100.0));
            manager.on_touch_move(1, make_point(1, 400.0 - i as f32 * 20.0, 100.0));
        }
        
        assert_eq!(manager.finger_point_count(0), 10);
        assert_eq!(manager.finger_point_count(1), 10);
    }

    #[test]
    fn test_async_search() {
        let manager = DualSearchManager::new();
        
        // Simulate a complete gesture
        manager.on_touch_down(0, make_point(0, 100.0, 100.0));
        for i in 1..20 {
            manager.on_touch_move(0, make_point(0, 100.0 + i as f32 * 15.0, 100.0));
        }
        manager.on_touch_up(0, make_point(0, 400.0, 100.0));
        
        // Wait for async search to complete
        thread::sleep(Duration::from_millis(100));
        
        // Poll result
        let result = manager.poll_result();
        assert!(result.is_some());
        
        let result = result.unwrap();
        assert_eq!(result.pointer_id, 0);
        assert!(!result.candidates.is_empty());
    }

    #[test]
    fn test_dual_finger_search() {
        let manager = DualSearchManager::new();
        
        // Finger 0: complete gesture
        manager.on_touch_down(0, make_point(0, 100.0, 100.0));
        for i in 1..15 {
            manager.on_touch_move(0, make_point(0, 100.0 + i as f32 * 20.0, 100.0));
        }
        
        // Finger 1: start gesture
        manager.on_touch_down(1, make_point(1, 500.0, 100.0));
        for i in 1..10 {
            manager.on_touch_move(1, make_point(1, 500.0 + i as f32 * 20.0, 100.0));
        }
        
        // Finger 0: finish (triggers search)
        manager.on_touch_up(0, make_point(0, 400.0, 100.0));
        
        // Finger 1: continue
        for i in 10..20 {
            manager.on_touch_move(1, make_point(1, 500.0 + i as f32 * 20.0, 100.0));
        }
        
        // Finger 1: finish (triggers second search)
        manager.on_touch_up(1, make_point(1, 900.0, 100.0));
        
        // Wait for both searches
        thread::sleep(Duration::from_millis(200));
        
        // Should have 2 results
        let mut results = vec![];
        while let Some(r) = manager.poll_result() {
            results.push(r);
        }
        
        assert_eq!(results.len(), 2);
        
        // Both fingers should have results
        let pointer_ids: Vec<i32> = results.iter().map(|r| r.pointer_id).collect();
        assert!(pointer_ids.contains(&0));
        assert!(pointer_ids.contains(&1));
    }

    #[test]
    fn test_reset() {
        let manager = DualSearchManager::new();
        
        manager.on_touch_down(0, make_point(0, 100.0, 100.0));
        manager.on_touch_down(1, make_point(1, 200.0, 100.0));
        
        assert!(manager.is_finger_active(0));
        assert!(manager.is_finger_active(1));
        
        manager.reset();
        
        assert!(!manager.is_finger_active(0));
        assert!(!manager.is_finger_active(1));
        assert_eq!(manager.finger_point_count(0), 0);
        assert_eq!(manager.finger_point_count(1), 0);
    }
}
