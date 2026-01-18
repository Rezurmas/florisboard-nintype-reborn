// ============================================================================
// state.rs - Menedżer stanu gestów z bezpieczeństwem wątkowym
// ============================================================================
//
// Ten moduł zarządza stanem aktywnych gestów (ścieżek dotyku) w sposób
// bezpieczny dla wielu wątków. Jest zaprojektowany dla 60 FPS.
//
// ============================================================================

/// ============================================================================
/// # Esej: Race Conditions i Jak Rust Chroni Nas Przed Nimi
/// ============================================================================
///
/// ## Co to jest Race Condition?
///
/// **Race Condition** (wyścig) to błąd występujący gdy dwa lub więcej wątków
/// próbuje jednocześnie uzyskać dostęp do tych samych danych, a przynajmniej
/// jeden z nich je modyfikuje.
///
/// ```text
/// Scenariusz: Dwa wątki inkrementują counter = 0
///
/// Czas    Wątek 1              Wątek 2              counter (pamięć)
/// ─────   ──────────────────   ──────────────────   ─────────────────
/// t0                                                0
/// t1      READ counter (0)                          0
/// t2                           READ counter (0)     0
/// t3      ADD 1 → 1                                 0
/// t4                           ADD 1 → 1            0
/// t5      WRITE 1                                   1
/// t6                           WRITE 1              1 ← BŁĄD! Powinno być 2
/// ```
///
/// ## Typy Race Conditions
///
/// ### 1. Data Race (wyścig danych)
///
/// Dwa wątki uzyskują dostęp do tej samej lokacji pamięci,
/// przynajmniej jeden zapisuje, brak synchronizacji.
///
/// ```cpp
/// // C++ - kompiluje się, ale undefined behavior!
/// int shared_counter = 0;
///
/// void thread1() { shared_counter++; }
/// void thread2() { shared_counter++; }
/// // Wynik: może być 1, 2, lub cokolwiek innego
/// ```
///
/// ### 2. Race Condition (wyścig logiczny)
///
/// Nawet z poprawną synchronizacją, kolejność operacji może
/// prowadzić do nieoczekiwanych wyników.
///
/// ```text
/// if (!file_exists(path)) {
///     create_file(path);  // Inny wątek mógł utworzyć między sprawdzeniem!
/// }
/// ```
///
/// ## Jak C++ "Rozwiązuje" Problem?
///
/// C++ polega na **dyscyplinie programisty**:
///
/// ```cpp
/// #include <mutex>
///
/// std::mutex mtx;
/// int shared_counter = 0;
///
/// void safe_increment() {
///     std::lock_guard<std::mutex> lock(mtx);
///     shared_counter++;
/// }
///
/// void unsafe_increment() {
///     // Programista ZAPOMNIAŁ mutex!
///     shared_counter++;  // Kompiluje się bez ostrzeżenia
/// }
/// ```
///
/// **Problemy z podejściem C++**:
/// 1. Kompilator NIE sprawdza czy użyto mutex
/// 2. Łatwo zapomnieć o synchronizacji
/// 3. Deadlocki są trudne do wykrycia
/// 4. Błędy pojawiają się tylko czasami (heisenbug)
///
/// ## Jak Rust Rozwiązuje Problem NA POZIOMIE KOMPILACJI
///
/// Rust używa dwóch kluczowych mechanizmów:
///
/// ### 1. Ownership + Borrowing = Brak Data Races
///
/// ```rust
/// let mut data = vec![1, 2, 3];
///
/// // ❌ NIE KOMPILUJE SIĘ!
/// std::thread::spawn(|| {
///     data.push(4);  // Error: `data` borrowed after move
/// });
/// println!("{:?}", data);
/// ```
///
/// Kompilator widzi że `data` jest używane w wątku i w main!
///
/// ### 2. Send + Sync Traits
///
/// Rust ma dwa markery określające bezpieczeństwo wątkowe:
///
/// | Trait | Znaczenie | Przykłady |
/// |-------|-----------|-----------|
/// | `Send` | Można przenieść między wątkami | `String`, `Vec<T>` |
/// | `Sync` | Można współdzielić między wątkami | `Arc<T>`, `Mutex<T>` |
///
/// ```rust
/// // Rc<T> NIE jest Send ani Sync
/// let rc = Rc::new(5);
/// std::thread::spawn(move || {
///     println!("{}", rc);  // ❌ Error: Rc cannot be sent between threads
/// });
///
/// // Arc<T> jest Send i Sync
/// let arc = Arc::new(5);
/// std::thread::spawn(move || {
///     println!("{}", arc);  // ✅ OK
/// });
/// ```
///
/// ### 3. Mutex<T> Chroni Dane, Nie Kod
///
/// W C++, mutex chroni **sekcję kodu**. W Rust, `Mutex<T>` chroni **dane**:
///
/// ```rust
/// let shared = Arc::new(Mutex::new(vec![1, 2, 3]));
///
/// // JEDYNY sposób dostępu do danych to przez lock()
/// let mut guard = shared.lock().unwrap();
/// guard.push(4);  // ✅ Masz exclusive access
///
/// // ❌ NIE MA SPOSOBU na dostęp bez locka!
/// // shared.push(4);  // Error: no method `push` on Arc<Mutex<Vec>>
/// ```
///
/// ### 4. RwLock<T> dla Read-Heavy Workloads
///
/// ```rust
/// let shared = Arc::new(RwLock::new(data));
///
/// // Wiele wątków może czytać jednocześnie
/// let read_guard = shared.read().unwrap();
///
/// // Tylko jeden wątek może pisać
/// let write_guard = shared.write().unwrap();
/// ```
///
/// ## Porównanie: C++ vs Rust
///
/// ```cpp
/// // C++ - kompiluje się, race condition w runtime
/// std::vector<int> data;
/// std::mutex mtx;
///
/// void bug() {
///     data.push_back(1);  // Oops, zapomniałem mutex!
/// }
///
/// void safe() {
///     std::lock_guard lock(mtx);
///     data.push_back(1);
/// }
/// ```
///
/// ```rust
/// // Rust - NIE KOMPILUJE SIĘ bez poprawnej synchronizacji
/// let data = Arc::new(Mutex::new(Vec::new()));
///
/// // Próba dostępu bez lock:
/// // data.push(1);  // ❌ Error: no method `push`
///
/// // Jedyny sposób:
/// data.lock().unwrap().push(1);  // ✅ Wymuszony lock
/// ```
///
/// ## Dlaczego To Ma Znaczenie dla 60 FPS?
///
/// Przy 60 FPS mamy ~16.6ms na klatkę. Race conditions mogą powodować:
/// - **Janky rendering**: pomijane klatki
/// - **Phantom touches**: gesty "duchów"
/// - **Crashes**: undefined behavior
/// - **Memory corruption**: dane śmieciowe
///
/// Rust gwarantuje że:
/// - Nie ma data races (sprawdzane compile-time)
/// - Mutability jest controlled (ownership)
/// - Resources są cleaned up (RAII)
///
/// ## Wzorzec: Actor-Like State Manager
///
/// Dla 60 FPS używamy wzorca gdzie:
/// 1. Stan jest chroniony przez `RwLock` (read-heavy)
/// 2. Odczyty (rendering) są równoległe
/// 3. Zapisy (touch events) są zsynchronizowane
///
/// ```text
/// ┌─────────────────┐   read()   ┌────────────────────┐
/// │  Render Thread  │ ─────────▶ │                    │
/// └─────────────────┘            │                    │
///                                │  Arc<RwLock<State>>│
/// ┌─────────────────┐   write()  │                    │
/// │  Input Thread   │ ─────────▶ │                    │
/// └─────────────────┘            └────────────────────┘
/// ```
///
// ============================================================================

use std::collections::HashMap;
use std::sync::{Arc, RwLock, RwLockReadGuard, RwLockWriteGuard};
use std::time::Instant;

use crate::types::{TouchPoint, TouchAction, TouchEvent};

/// Maksymalna liczba jednoczesnych gestów (palców).
pub const MAX_CONCURRENT_PATHS: usize = 10;

/// Pojedyncza ścieżka gestu (sekwencja punktów dotyku).
#[derive(Debug, Clone)]
pub struct GesturePath {
    /// ID wskaźnika (palca)
    pub pointer_id: i32,
    /// Sekwencja punktów dotyku
    pub points: Vec<TouchPoint>,
    /// Czas rozpoczęcia gestu
    pub start_time: Instant,
    /// Czy gest jest aktywny (palec nadal dotyka)
    pub is_active: bool,
}

impl GesturePath {
    /// Tworzy nową ścieżkę gestu.
    pub fn new(pointer_id: i32, initial_point: TouchPoint) -> Self {
        Self {
            pointer_id,
            points: vec![initial_point],
            start_time: Instant::now(),
            is_active: true,
        }
    }
    
    /// Dodaje punkt do ścieżki.
    pub fn add_point(&mut self, point: TouchPoint) {
        self.points.push(point);
    }
    
    /// Kończy gest.
    pub fn finish(&mut self) {
        self.is_active = false;
    }
    
    /// Zwraca długość ścieżki (liczba punktów).
    pub fn len(&self) -> usize {
        self.points.len()
    }
    
    /// Czy ścieżka jest pusta?
    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }
    
    /// Zwraca pierwszy punkt.
    pub fn first(&self) -> Option<&TouchPoint> {
        self.points.first()
    }
    
    /// Zwraca ostatni punkt.
    pub fn last(&self) -> Option<&TouchPoint> {
        self.points.last()
    }
    
    /// Oblicza całkowitą długość ścieżki (suma odległości).
    pub fn total_length(&self) -> f32 {
        self.points.windows(2)
            .map(|w| w[0].distance_to(&w[1]))
            .sum()
    }
    
    /// Czas trwania gestu w milisekundach.
    pub fn duration_ms(&self) -> u64 {
        self.start_time.elapsed().as_millis() as u64
    }
}

/// Wewnętrzny stan menedżera gestów.
#[derive(Debug, Default)]
pub struct GestureState {
    /// Aktywne ścieżki gestów, indeksowane po pointer_id
    pub paths: HashMap<i32, GesturePath>,
    /// Licznik wszystkich przetworzonych gestów
    pub total_gestures: u64,
    /// Ostatni timestamp aktualizacji
    pub last_update: Option<Instant>,
}

impl GestureState {
    /// Tworzy nowy, pusty stan.
    pub fn new() -> Self {
        Self::default()
    }
    
    /// Liczba aktywnych gestów.
    pub fn active_count(&self) -> usize {
        self.paths.values().filter(|p| p.is_active).count()
    }
    
    /// Czy mamy aktywny dual-finger gesture?
    pub fn is_dual_active(&self) -> bool {
        self.active_count() >= 2
    }
}

/// Thread-safe menedżer stanu gestów.
///
/// # Bezpieczeństwo wątkowe
///
/// Ten menedżer używa `RwLock` dla optymalnej wydajności:
/// - **Wiele równoczesnych odczytów** (np. rendering trail)
/// - **Exclusive zapisy** (np. dodawanie punktów)
///
/// # Wzorzec użycia
///
/// ```rust
/// let manager = GestureStateManager::new();
/// 
/// // Wątek Input
/// manager.handle_touch(event);
///
/// // Wątek Render (może być równoległy z innymi odczytami!)
/// let paths = manager.get_active_paths();
/// ```
///
/// # Dlaczego Arc<RwLock<T>> zamiast Mutex<T>?
///
/// | Operacja | Mutex | RwLock |
/// |----------|-------|--------|
/// | 1 writer | ✅ locked | ✅ locked |
/// | N readers | ❌ sequential | ✅ parallel |
///
/// Dla 60 FPS, rendering (odczyt) jest znacznie częstszy niż touch events
/// (zapis), więc RwLock jest optymalny.
#[derive(Debug, Clone)]
pub struct GestureStateManager {
    /// Współdzielony stan chroniony przez RwLock
    state: Arc<RwLock<GestureState>>,
}

impl Default for GestureStateManager {
    fn default() -> Self {
        Self::new()
    }
}

impl GestureStateManager {
    /// Tworzy nowy menedżer stanu.
    pub fn new() -> Self {
        Self {
            state: Arc::new(RwLock::new(GestureState::new())),
        }
    }
    
    /// Zwraca klon Arc dla współdzielenia między wątkami.
    ///
    /// # Przykład
    ///
    /// ```rust
    /// let manager = GestureStateManager::new();
    /// let manager_clone = manager.clone_arc();
    ///
    /// std::thread::spawn(move || {
    ///     // manager_clone może być używany w tym wątku
    /// });
    /// ```
    pub fn clone_arc(&self) -> Self {
        Self {
            state: Arc::clone(&self.state),
        }
    }
    
    // =========================================================================
    // ODCZYTY (mogą być równoległe)
    // =========================================================================
    
    /// Uzyskuje read lock na stan.
    ///
    /// Wiele wątków może trzymać read lock jednocześnie.
    fn read(&self) -> RwLockReadGuard<'_, GestureState> {
        self.state.read().expect("RwLock poisoned")
    }
    
    /// Zwraca liczbę aktywnych ścieżek.
    pub fn active_path_count(&self) -> usize {
        self.read().active_count()
    }
    
    /// Sprawdza czy mamy aktywny dual-finger gesture.
    pub fn is_dual_gesture_active(&self) -> bool {
        self.read().is_dual_active()
    }
    
    /// Zwraca kopię aktywnych ścieżek (dla renderingu).
    ///
    /// # Uwaga o wydajności
    ///
    /// Ta metoda klonuje dane. Dla 60 FPS, rozważ użycie
    /// `with_active_paths` aby uniknąć alokacji.
    pub fn get_active_paths(&self) -> Vec<GesturePath> {
        self.read()
            .paths
            .values()
            .filter(|p| p.is_active)
            .cloned()
            .collect()
    }
    
    /// Wykonuje funkcję z dostępem do aktywnych ścieżek (bez klonowania).
    ///
    /// # Przykład
    ///
    /// ```rust
    /// manager.with_active_paths(|paths| {
    ///     for path in paths {
    ///         render_trail(&path.points);
    ///     }
    /// });
    /// ```
    pub fn with_active_paths<F, R>(&self, f: F) -> R
    where
        F: FnOnce(Vec<&GesturePath>) -> R,
    {
        let state = self.read();
        let active: Vec<&GesturePath> = state
            .paths
            .values()
            .filter(|p| p.is_active)
            .collect();
        f(active)
    }
    
    /// Zwraca statystyki stanu.
    pub fn stats(&self) -> GestureStats {
        let state = self.read();
        GestureStats {
            active_paths: state.active_count(),
            total_paths: state.paths.len(),
            total_gestures: state.total_gestures,
        }
    }
    
    // =========================================================================
    // ZAPISY (exclusive access)
    // =========================================================================
    
    /// Uzyskuje write lock na stan.
    fn write(&self) -> RwLockWriteGuard<'_, GestureState> {
        self.state.write().expect("RwLock poisoned")
    }
    
    /// Obsługuje zdarzenie dotyku.
    ///
    /// # Thread Safety
    ///
    /// Ta metoda uzyskuje exclusive write lock.
    /// Inne wątki (nawet czytające) będą zablokowane.
    pub fn handle_touch(&self, event: TouchEvent) {
        let mut state = self.write();
        state.last_update = Some(Instant::now());
        
        match event.action {
            TouchAction::Down | TouchAction::PointerDown => {
                // Nowy gest
                let path = GesturePath::new(event.point.id, event.point);
                state.paths.insert(event.point.id, path);
                state.total_gestures += 1;
                
                log::debug!(
                    "New gesture started: pointer_id={}, pos=({:.1}, {:.1})",
                    event.point.id, event.point.x, event.point.y
                );
            }
            
            TouchAction::Move => {
                // Aktualizacja istniejącego gestu
                if let Some(path) = state.paths.get_mut(&event.point.id) {
                    path.add_point(event.point);
                }
            }
            
            TouchAction::Up | TouchAction::PointerUp | TouchAction::Cancel => {
                // Koniec gestu
                if let Some(path) = state.paths.get_mut(&event.point.id) {
                    path.add_point(event.point);
                    path.finish();
                    
                    log::debug!(
                        "Gesture finished: pointer_id={}, points={}, length={:.1}px",
                        event.point.id, path.len(), path.total_length()
                    );
                }
            }
        }
    }
    
    /// Usuwa zakończone gesty z pamięci.
    ///
    /// Wywołuj okresowo aby zapobiec wyciekowi pamięci.
    pub fn cleanup_finished(&self) {
        let mut state = self.write();
        state.paths.retain(|_, path| path.is_active);
    }
    
    /// Resetuje cały stan (np. przy zmianie aktywności).
    pub fn reset(&self) {
        let mut state = self.write();
        state.paths.clear();
        state.last_update = None;
        log::info!("GestureStateManager reset");
    }
}

/// Statystyki stanu gestów.
#[derive(Debug, Clone, Copy)]
pub struct GestureStats {
    /// Liczba aktywnych ścieżek
    pub active_paths: usize,
    /// Całkowita liczba ścieżek (włącznie z zakończonymi)
    pub total_paths: usize,
    /// Całkowita liczba gestów od startu
    pub total_gestures: u64,
}

// ============================================================================
// TESTY
// ============================================================================
#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn make_touch(id: i32, x: f32, y: f32) -> TouchPoint {
        TouchPoint::new(id, x, y, 0)
    }

    fn make_event(point: TouchPoint, action: TouchAction) -> TouchEvent {
        TouchEvent::new(point, action, 0, 1)
    }

    #[test]
    fn test_gesture_path_creation() {
        let point = make_touch(0, 100.0, 200.0);
        let path = GesturePath::new(0, point);
        
        assert!(path.is_active);
        assert_eq!(path.len(), 1);
        assert_eq!(path.pointer_id, 0);
    }

    #[test]
    fn test_gesture_path_total_length() {
        let mut path = GesturePath::new(0, make_touch(0, 0.0, 0.0));
        path.add_point(make_touch(0, 3.0, 4.0));  // distance = 5
        path.add_point(make_touch(0, 3.0, 0.0));  // distance = 4
        
        let length = path.total_length();
        assert!((length - 9.0).abs() < 0.001);
    }

    #[test]
    fn test_manager_handle_touch() {
        let manager = GestureStateManager::new();
        
        // Start gesture
        let down_event = make_event(make_touch(0, 100.0, 100.0), TouchAction::Down);
        manager.handle_touch(down_event);
        
        assert_eq!(manager.active_path_count(), 1);
        
        // Move
        let move_event = make_event(make_touch(0, 150.0, 150.0), TouchAction::Move);
        manager.handle_touch(move_event);
        
        // End gesture
        let up_event = make_event(make_touch(0, 200.0, 200.0), TouchAction::Up);
        manager.handle_touch(up_event);
        
        assert_eq!(manager.active_path_count(), 0);
    }

    #[test]
    fn test_manager_dual_gesture() {
        let manager = GestureStateManager::new();
        
        // Start first finger
        manager.handle_touch(make_event(make_touch(0, 100.0, 100.0), TouchAction::Down));
        assert!(!manager.is_dual_gesture_active());
        
        // Start second finger
        manager.handle_touch(make_event(make_touch(1, 300.0, 100.0), TouchAction::PointerDown));
        assert!(manager.is_dual_gesture_active());
    }

    #[test]
    fn test_manager_thread_safety() {
        let manager = GestureStateManager::new();
        let counter = Arc::new(AtomicUsize::new(0));
        
        let mut handles = vec![];
        
        // Spawn multiple reader threads
        for _ in 0..4 {
            let m = manager.clone_arc();
            let c = Arc::clone(&counter);
            handles.push(thread::spawn(move || {
                for _ in 0..100 {
                    let _ = m.active_path_count();
                    c.fetch_add(1, Ordering::Relaxed);
                }
            }));
        }
        
        // Spawn writer thread
        {
            let m = manager.clone_arc();
            handles.push(thread::spawn(move || {
                for i in 0..50 {
                    let event = make_event(
                        make_touch(i, i as f32, i as f32),
                        TouchAction::Down
                    );
                    m.handle_touch(event);
                }
            }));
        }
        
        for h in handles {
            h.join().unwrap();
        }
        
        // Verify no crashes, deadlocks, or panics
        assert!(counter.load(Ordering::Relaxed) > 0);
    }

    #[test]
    fn test_manager_cleanup() {
        let manager = GestureStateManager::new();
        
        // Create and finish some gestures
        for i in 0..5 {
            manager.handle_touch(make_event(make_touch(i, 0.0, 0.0), TouchAction::Down));
            manager.handle_touch(make_event(make_touch(i, 10.0, 10.0), TouchAction::Up));
        }
        
        let stats_before = manager.stats();
        assert_eq!(stats_before.total_paths, 5);
        assert_eq!(stats_before.active_paths, 0);
        
        manager.cleanup_finished();
        
        let stats_after = manager.stats();
        assert_eq!(stats_after.total_paths, 0);
    }
}
