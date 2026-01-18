// ============================================================================
// rust_core/src/gesture.rs - Rozpoznawanie gestów
// ============================================================================
//
// Ten moduł odpowiada za:
// 1. Śledzenie punktów dotyku (touch points)
// 2. Rozpoznawanie kierunku gestu (swipe direction)
// 3. Wykrywanie gestów dual-swipe (dwa palce jednocześnie)
//
// ============================================================================

use log::{debug, trace};

/// Kierunek gestu przesunięcia.
///
/// Reprezentuje 8 głównych kierunków + neutralny (brak ruchu).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]  // Reprezentacja jako i32 dla kompatybilności z JNI
pub enum SwipeDirection {
    /// Brak wyraźnego kierunku
    None = 0,
    /// Przesunięcie w górę (↑)
    Up = 1,
    /// Przesunięcie w prawo (→)
    Right = 2,
    /// Przesunięcie w dół (↓)
    Down = 3,
    /// Przesunięcie w lewo (←)
    Left = 4,
    /// Przesunięcie w górę-prawo (↗)
    UpRight = 5,
    /// Przesunięcie w dół-prawo (↘)
    DownRight = 6,
    /// Przesunięcie w dół-lewo (↙)
    DownLeft = 7,
    /// Przesunięcie w górę-lewo (↖)
    UpLeft = 8,
}

impl SwipeDirection {
    /// Konwertuje kierunek na kod numeryczny (dla JNI).
    pub fn to_code(self) -> i32 {
        self as i32
    }

    /// Tworzy kierunek z kodu numerycznego.
    pub fn from_code(code: i32) -> Option<Self> {
        match code {
            0 => Some(Self::None),
            1 => Some(Self::Up),
            2 => Some(Self::Right),
            3 => Some(Self::Down),
            4 => Some(Self::Left),
            5 => Some(Self::UpRight),
            6 => Some(Self::DownRight),
            7 => Some(Self::DownLeft),
            8 => Some(Self::UpLeft),
            _ => None,
        }
    }
}

/// Punkt gestu z koordynatami i timestampem.
///
/// Używany do śledzenia ruchu palca na ekranie.
#[derive(Debug, Clone, Copy)]
pub struct GesturePoint {
    /// Koordynat X (piksele)
    pub x: f32,
    /// Koordynat Y (piksele)
    pub y: f32,
    /// Timestamp w milisekundach (od ACTION_DOWN)
    pub timestamp_ms: u64,
    /// ID wskaźnika (dla multi-touch)
    pub pointer_id: i32,
}

impl GesturePoint {
    /// Tworzy nowy punkt gestu.
    pub fn new(x: f32, y: f32, timestamp_ms: u64, pointer_id: i32) -> Self {
        Self { x, y, timestamp_ms, pointer_id }
    }

    /// Oblicza odległość do innego punktu.
    pub fn distance_to(&self, other: &GesturePoint) -> f32 {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        (dx * dx + dy * dy).sqrt()
    }

    /// Oblicza kąt do innego punktu (w radianach).
    ///
    /// Zwraca kąt w zakresie [-π, π], gdzie:
    /// - 0 = prawo
    /// - π/2 = dół
    /// - π lub -π = lewo
    /// - -π/2 = góra
    pub fn angle_to(&self, other: &GesturePoint) -> f32 {
        let dx = other.x - self.x;
        let dy = other.y - self.y;
        dy.atan2(dx)
    }
}

/// Tracker śledzący sekwencję punktów gestu.
///
/// Zbiera punkty i analizuje je aby rozpoznać gest.
#[derive(Debug)]
pub struct GestureTracker {
    /// Punkty zebrane podczas gestu
    points: Vec<GesturePoint>,
    /// Minimalny dystans uznawany za gest (piksele)
    min_swipe_distance: f32,
    /// ID wskaźnika który śledzimy
    pointer_id: i32,
}

impl GestureTracker {
    /// Domyślny minimalny dystans swipe (50 pikseli).
    pub const DEFAULT_MIN_DISTANCE: f32 = 50.0;

    /// Tworzy nowy tracker dla danego wskaźnika.
    pub fn new(pointer_id: i32) -> Self {
        Self {
            points: Vec::with_capacity(64),
            min_swipe_distance: Self::DEFAULT_MIN_DISTANCE,
            pointer_id,
        }
    }

    /// Ustawia minimalny dystans swipe.
    pub fn with_min_distance(mut self, distance: f32) -> Self {
        self.min_swipe_distance = distance;
        self
    }

    /// Dodaje punkt do śledzenia.
    pub fn add_point(&mut self, point: GesturePoint) {
        trace!("GestureTracker: add_point {:?}", point);
        self.points.push(point);
    }

    /// Resetuje tracker (np. po zakończeniu gestu).
    pub fn reset(&mut self) {
        self.points.clear();
    }

    /// Analizuje zebrane punkty i zwraca rozpoznany kierunek.
    ///
    /// Zwraca `SwipeDirection::None` jeśli:
    /// - Za mało punktów
    /// - Dystans poniżej minimum
    /// - Nie można określić kierunku
    pub fn analyze(&self) -> SwipeDirection {
        if self.points.len() < 2 {
            debug!("GestureTracker: za mało punktów ({})", self.points.len());
            return SwipeDirection::None;
        }

        let first = &self.points[0];
        let last = &self.points[self.points.len() - 1];

        let distance = first.distance_to(last);
        if distance < self.min_swipe_distance {
            debug!("GestureTracker: dystans {} < min {}", distance, self.min_swipe_distance);
            return SwipeDirection::None;
        }

        let angle = first.angle_to(last);
        angle_to_direction(angle)
    }

    /// Zwraca liczbę zebranych punktów.
    pub fn point_count(&self) -> usize {
        self.points.len()
    }
}

/// Konwertuje kąt (radiany) na kierunek swipe.
///
/// Dzieli okrąg na 8 sektorów po 45°.
fn angle_to_direction(angle: f32) -> SwipeDirection {
    use std::f32::consts::PI;

    // Normalizuj kąt do zakresu [0, 2π)
    let normalized = if angle < 0.0 { angle + 2.0 * PI } else { angle };
    
    // Każdy sektor ma 45° (π/4 radianów)
    // Przesunięcie o pół sektora (22.5°) aby granice były między kierunkami
    let sector = ((normalized + PI / 8.0) / (PI / 4.0)) as i32 % 8;

    match sector {
        0 => SwipeDirection::Right,      // ~0°
        1 => SwipeDirection::DownRight,  // ~45°
        2 => SwipeDirection::Down,       // ~90°
        3 => SwipeDirection::DownLeft,   // ~135°
        4 => SwipeDirection::Left,       // ~180°
        5 => SwipeDirection::UpLeft,     // ~225°
        6 => SwipeDirection::Up,         // ~270°
        7 => SwipeDirection::UpRight,    // ~315°
        _ => SwipeDirection::None,
    }
}

/// Analizuje kierunek na podstawie różnicy współrzędnych.
///
/// Uproszczona wersja używana przez `process_gesture()`.
pub fn analyze_direction(dx: i32, dy: i32) -> i32 {
    // Próg minimalnego ruchu
    const THRESHOLD: i32 = 10;

    if dx.abs() < THRESHOLD && dy.abs() < THRESHOLD {
        return SwipeDirection::None.to_code();
    }

    // Określ dominujący kierunek
    if dx.abs() > dy.abs() {
        // Ruch poziomy dominuje
        if dx > 0 {
            SwipeDirection::Right.to_code()
        } else {
            SwipeDirection::Left.to_code()
        }
    } else {
        // Ruch pionowy dominuje
        if dy > 0 {
            SwipeDirection::Down.to_code()
        } else {
            SwipeDirection::Up.to_code()
        }
    }
}

// ============================================================================
// TESTY
// ============================================================================
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_swipe_direction_codes() {
        assert_eq!(SwipeDirection::None.to_code(), 0);
        assert_eq!(SwipeDirection::Up.to_code(), 1);
        assert_eq!(SwipeDirection::Right.to_code(), 2);
    }

    #[test]
    fn test_swipe_direction_from_code() {
        assert_eq!(SwipeDirection::from_code(1), Some(SwipeDirection::Up));
        assert_eq!(SwipeDirection::from_code(99), None);
    }

    #[test]
    fn test_gesture_point_distance() {
        let p1 = GesturePoint::new(0.0, 0.0, 0, 0);
        let p2 = GesturePoint::new(3.0, 4.0, 100, 0);
        
        let distance = p1.distance_to(&p2);
        assert!((distance - 5.0).abs() < 0.001);
    }

    #[test]
    fn test_gesture_tracker_basic() {
        let mut tracker = GestureTracker::new(0)
            .with_min_distance(10.0);

        tracker.add_point(GesturePoint::new(0.0, 0.0, 0, 0));
        tracker.add_point(GesturePoint::new(100.0, 0.0, 100, 0));

        let direction = tracker.analyze();
        assert_eq!(direction, SwipeDirection::Right);
    }

    #[test]
    fn test_analyze_direction() {
        assert_eq!(analyze_direction(50, 0), SwipeDirection::Right.to_code());
        assert_eq!(analyze_direction(-50, 0), SwipeDirection::Left.to_code());
        assert_eq!(analyze_direction(0, 50), SwipeDirection::Down.to_code());
        assert_eq!(analyze_direction(0, -50), SwipeDirection::Up.to_code());
    }
}
