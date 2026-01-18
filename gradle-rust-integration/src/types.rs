// ============================================================================
// types.rs - Struktury danych FFI-compatible dla punktów dotyku
// ============================================================================
//
// Ten moduł definiuje struktury danych używane do przekazywania informacji
// o dotykach między Kotlin/Java a Rust przez JNI.
//
// ============================================================================

/// ============================================================================
/// # Esej: Data Alignment i Wydajność CPU Cache
/// ============================================================================
///
/// ## Wprowadzenie: Dlaczego Kolejność Pól Ma Znaczenie?
///
/// Kiedy definiujesz strukturę w dowolnym języku programowania, możesz myśleć
/// że pola są po prostu "obok siebie" w pamięci. To nie do końca prawda.
/// Kompilator często wstawia **padding** (puste bajty) między polami,
/// aby zapewnić **wyrównanie** (alignment) wymagane przez CPU.
///
/// ```text
/// Naiwne oczekiwanie:          Rzeczywisty układ:
/// ┌───┬───────┬───────┐        ┌───┬───┬───────┬───────┐
/// │id │   x   │   y   │        │id │PAD│   x   │   y   │
/// │4B │  4B   │  4B   │        │4B │4B │  4B   │  4B   │
/// └───┴───────┴───────┘        └───┴───┴───────┴───────┘
/// Rozmiar: 12 bajtów           Rozmiar: 16 bajtów!
/// ```
///
/// ## Co to jest Data Alignment?
///
/// **Alignment** to wymaganie, aby dane typu T były umieszczone pod adresem
/// podzielnym przez pewną liczbę (zazwyczaj rozmiar T lub potęgę dwójki).
///
/// | Typ      | Rozmiar | Alignment | Adresy OK      |
/// |----------|---------|-----------|----------------|
/// | `i8`/`u8`| 1 bajt  | 1         | 0, 1, 2, 3...  |
/// | `i16`    | 2 bajty | 2         | 0, 2, 4, 6...  |
/// | `i32`    | 4 bajty | 4         | 0, 4, 8, 12... |
/// | `i64`    | 8 bajtów| 8         | 0, 8, 16, 24...|
/// | `f32`    | 4 bajty | 4         | 0, 4, 8, 12... |
/// | `f64`    | 8 bajtów| 8         | 0, 8, 16, 24...|
///
/// ### Dlaczego CPU wymaga alignment?
///
/// Nowoczesne procesory odczytują pamięć w **cache lines** (zazwyczaj 64 bajty).
/// Gdy dane są źle wyrównane:
///
/// 1. **Dwa odczyty zamiast jednego**: Jeśli `i64` leży na granicy dwóch
///    cache lines, CPU musi wykonać dwa odczyty i złożyć wynik.
///
/// 2. **Atomicity violation**: Niektóre operacje atomowe wymagają wyrównania.
///    Źle wyrównany atomic może nie być rzeczywiście atomowy!
///
/// 3. **SIMD failure**: Instrukcje wektorowe (SSE, AVX, NEON) wymagają
///    ścisłego wyrównania (np. 16 lub 32 bajty).
///
/// ```text
/// Cache line (64 bajty):
/// ┌────────────────────────────────────────────────────────────────┐
/// │                           Cache Line 0                         │
/// └────────────────────────────────────────────────────────────────┘
/// ┌────────────────────────────────────────────────────────────────┐
/// │                           Cache Line 1                         │
/// └────────────────────────────────────────────────────────────────┘
///
/// Źle wyrównany i64 (na granicy):
///           ├────i64────┤
/// ──────────┼───────────┼──────────
/// Cache 0   │///////////│ Cache 1
/// ──────────┴───────────┴──────────
///           ^ Wymaga 2 odczytów!
/// ```
///
/// ## Padding i Rozmiar Struktury
///
/// Rozważmy strukturę z polami różnych rozmiarów:
///
/// ```rust
/// struct BadOrder {
///     a: u8,    // 1 bajt
///     b: i64,   // 8 bajtów (wymaga alignment 8)
///     c: u16,   // 2 bajty
/// }
/// ```
///
/// Układ w pamięci:
/// ```text
/// Offset:  0   1   2   3   4   5   6   7   8               16  17  18
///         ┌───┬───┬───┬───┬───┬───┬───┬───┬───────────────┬───┬───┬───┐
///         │ a │PAD│PAD│PAD│PAD│PAD│PAD│PAD│       b       │ c │PAD│...│
///         └───┴───┴───┴───┴───┴───┴───┴───┴───────────────┴───┴───┴───┘
///             │_______padding (7B)_______│                │pad│
/// ```
///
/// Rozmiar: 24 bajty (zamiast teoretycznych 11!)
///
/// Teraz ta sama struktura z **optymalną kolejnością**:
///
/// ```rust
/// struct GoodOrder {
///     b: i64,   // 8 bajtów - największy pierwszy
///     c: u16,   // 2 bajty
///     a: u8,    // 1 bajt
/// }
/// ```
///
/// Układ w pamięci:
/// ```text
/// Offset:  0               8   10  11
///         ┌───────────────┬───┬───┬───┬───┬───┬───┬───┬───┐
///         │       b       │ c │ a │PAD│PAD│PAD│PAD│PAD│PAD│
///         └───────────────┴───┴───┴───┴───┴───┴───┴───┴───┘
/// ```
///
/// Rozmiar: 16 bajtów (oszczędność 8 bajtów = 33%!)
///
/// ## Zasada Złota: Sortuj Pola Od Największego Do Najmniejszego
///
/// Aby zminimalizować padding:
/// 1. Umieść pola 8-bajtowe na początku (i64, f64, pointery)
/// 2. Następnie pola 4-bajtowe (i32, f32)
/// 3. Potem pola 2-bajtowe (i16, u16)
/// 4. Na końcu pola 1-bajtowe (i8, u8, bool)
///
/// ## Cache Line Optimization
///
/// Oprócz alignment, warto myśleć o **cache locality**:
///
/// ### False Sharing
///
/// Gdy dwa wątki modyfikują różne pola w tej samej cache line,
/// powstaje **false sharing** - cache line jest stale invalidowana:
///
/// ```text
/// Wątek 1 modyfikuje: x
/// Wątek 2 modyfikuje: y
///
/// ┌─────────────────────────────────────────────┐
/// │  x  │  y  │  ...pozostałe dane...          │
/// └─────────────────────────────────────────────┘
///       ↑ Ta sama cache line = konflikt!
/// ```
///
/// Rozwiązanie: padding między polami modyfikowanymi przez różne wątki.
///
/// ### Hot/Cold Splitting
///
/// Pola często używane razem powinny być obok siebie:
///
/// ```rust
/// // Źle: hot i cold przemieszane
/// struct Player {
///     position: Vec3,    // hot - używane co klatkę
///     name: String,      // cold - używane rzadko
///     velocity: Vec3,    // hot
///     high_score: i32,   // cold
/// }
///
/// // Dobrze: hot pola razem
/// struct Player {
///     // Hot data - używane każdą klatkę
///     position: Vec3,
///     velocity: Vec3,
///     
///     // Cold data - używane sporadycznie
///     name: String,
///     high_score: i32,
/// }
/// ```
///
/// ## repr(C) vs repr(Rust)
///
/// Rust domyślnie może **reorderować pola** struktury dla optymalizacji.
/// To znaczy że układ w pamięci może być inny niż kolejność w kodzie!
///
/// `#[repr(C)]` wymusza układ zgodny z C:
/// - Pola w kolejności deklaracji
/// - Padding zgodny ze standardem C ABI
/// - Wymagane dla FFI (JNI, C interop)
///
/// ```rust
/// #[repr(C)]  // Gwarantuje układ C-like
/// struct TouchPoint {
///     id: i32,        // offset 0
///     x: f32,         // offset 4
///     y: f32,         // offset 8
///     timestamp: i64, // offset 16 (alignment 8 wymusza padding!)
/// }
/// ```
///
/// ## Nasz TouchPoint - Analiza
///
/// ```rust
/// #[repr(C)]
/// struct TouchPoint {
///     id: i32,        // 4 bajty, offset 0
///     x: f32,         // 4 bajty, offset 4
///     y: f32,         // 4 bajty, offset 8
///     timestamp: i64, // 8 bajtów, offset 16 (padding 4 bajty przed!)
/// }
/// // Całkowity rozmiar: 24 bajty
/// ```
///
/// Czy można lepiej? TAK - przestawiając pola:
///
/// ```rust
/// #[repr(C)]
/// struct TouchPointOptimized {
///     timestamp: i64, // 8 bajtów, offset 0
///     x: f32,         // 4 bajty, offset 8
///     y: f32,         // 4 bajty, offset 12
///     id: i32,        // 4 bajty, offset 16
/// }
/// // Całkowity rozmiar: 20 bajtów - oszczędność 4 bajty!
/// ```
///
/// Jednak dla JNI używamy oryginalnej kolejności dla czytelności
/// i kompatybilności z kodem Java (gdzie kolejność pól też ma znaczenie).
///
/// ## Weryfikacja w Rust
///
/// Możesz sprawdzić rozmiar i wyrównanie struktury:
///
/// ```rust
/// assert_eq!(std::mem::size_of::<TouchPoint>(), 24);
/// assert_eq!(std::mem::align_of::<TouchPoint>(), 8);
/// ```
///
/// ## Podsumowanie
///
/// | Aspekt | Zalecenie |
/// |--------|-----------|
/// | Kolejność pól | Od największego do najmniejszego |
/// | FFI | Zawsze `#[repr(C)]` |
/// | Multithreading | Unikaj false sharing |
/// | Cache | Grupuj hot data razem |
/// | Weryfikacja | Używaj `size_of`, `align_of` |
///
// ============================================================================

use std::fmt;

/// Punkt dotyku z identyfikatorem, współrzędnymi i timestampem.
///
/// Ta struktura jest `repr(C)` dla kompatybilności z JNI.
/// Może być bezpiecznie przekazywana przez granicę FFI.
///
/// # Memory Layout
///
/// ```text
/// Offset  Field      Size   Alignment
/// ------  ---------  -----  ---------
/// 0       id         4B     4
/// 4       x          4B     4
/// 8       y          4B     4
/// 12      (padding)  4B     -
/// 16      timestamp  8B     8
/// ------
/// Total: 24 bytes, Alignment: 8
/// ```
///
/// # Przykład użycia
///
/// ```rust
/// let touch = TouchPoint::new(0, 100.5, 200.3, 1234567890);
/// assert_eq!(touch.id, 0);
/// ```
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TouchPoint {
    /// Unikalny identyfikator wskaźnika (palca).
    /// Android przypisuje ID od 0 dla każdego aktywnego dotyku.
    /// ID może być reużywany po ACTION_UP.
    pub id: i32,
    
    /// Współrzędna X w pikselach (względem widoku).
    /// Może być ułamkowa dla subpixel precision.
    pub x: f32,
    
    /// Współrzędna Y w pikselach (względem widoku).
    pub y: f32,
    
    /// Timestamp w nanosekundach od uruchomienia systemu.
    /// Używaj `SystemClock.elapsedRealtimeNanos()` w Kotlin.
    pub timestamp: i64,
}

impl TouchPoint {
    /// Tworzy nowy punkt dotyku.
    #[inline]
    pub const fn new(id: i32, x: f32, y: f32, timestamp: i64) -> Self {
        Self { id, x, y, timestamp }
    }
    
    /// Oblicza odległość do innego punktu (Euclidean distance).
    #[inline]
    pub fn distance_to(&self, other: &TouchPoint) -> f32 {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        (dx * dx + dy * dy).sqrt()
    }
    
    /// Oblicza różnicę czasu w milisekundach.
    #[inline]
    pub fn time_delta_ms(&self, other: &TouchPoint) -> f64 {
        (self.timestamp - other.timestamp).abs() as f64 / 1_000_000.0
    }
    
    /// Oblicza prędkość (piksele/sekundę) do innego punktu.
    #[inline]
    pub fn velocity_to(&self, other: &TouchPoint) -> f32 {
        let distance = self.distance_to(other);
        let time_sec = self.time_delta_ms(other) / 1000.0;
        if time_sec > 0.0 {
            distance / time_sec as f32
        } else {
            0.0
        }
    }
}

impl Default for TouchPoint {
    fn default() -> Self {
        Self::new(0, 0.0, 0.0, 0)
    }
}

impl fmt::Display for TouchPoint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Touch[{}]({:.1}, {:.1})", self.id, self.x, self.y)
    }
}

/// Zdarzenie dotyku z typem akcji.
///
/// Odpowiada Android MotionEvent z uproszczonym API.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TouchAction {
    /// Pierwszy palec dotknął ekranu (ACTION_DOWN)
    Down = 0,
    /// Palec się poruszył (ACTION_MOVE)
    Move = 1,
    /// Ostatni palec opuścił ekran (ACTION_UP)
    Up = 2,
    /// Gest anulowany (ACTION_CANCEL)
    Cancel = 3,
    /// Dodatkowy palec dotknął (ACTION_POINTER_DOWN)
    PointerDown = 5,
    /// Dodatkowy palec opuścił (ACTION_POINTER_UP)
    PointerUp = 6,
}

impl TouchAction {
    /// Konwertuje kod Android MotionEvent na TouchAction.
    pub fn from_android_action(action: i32) -> Option<Self> {
        match action {
            0 => Some(TouchAction::Down),
            1 => Some(TouchAction::Up),
            2 => Some(TouchAction::Move),
            3 => Some(TouchAction::Cancel),
            5 => Some(TouchAction::PointerDown),
            6 => Some(TouchAction::PointerUp),
            _ => None,
        }
    }
    
    /// Czy to początek gestu dla tego palca?
    pub fn is_down(&self) -> bool {
        matches!(self, TouchAction::Down | TouchAction::PointerDown)
    }
    
    /// Czy to koniec gestu dla tego palca?
    pub fn is_up(&self) -> bool {
        matches!(self, TouchAction::Up | TouchAction::PointerUp | TouchAction::Cancel)
    }
}

/// Pojedyncze zdarzenie dotyku (punkt + akcja).
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct TouchEvent {
    /// Punkt dotyku (współrzędne, id, timestamp)
    pub point: TouchPoint,
    /// Typ akcji (down, move, up)
    pub action: TouchAction,
    /// Indeks wskaźnika w tablicy pointerów (dla multi-touch)
    pub pointer_index: i32,
    /// Liczba aktywnych wskaźników
    pub pointer_count: i32,
}

impl TouchEvent {
    /// Tworzy nowe zdarzenie dotyku.
    pub const fn new(point: TouchPoint, action: TouchAction, pointer_index: i32, pointer_count: i32) -> Self {
        Self { point, action, pointer_index, pointer_count }
    }
    
    /// Czy to zdarzenie dla pierwszego palca?
    pub fn is_primary(&self) -> bool {
        self.pointer_index == 0
    }
    
    /// Czy mamy multi-touch (więcej niż 1 palec)?
    pub fn is_multitouch(&self) -> bool {
        self.pointer_count > 1
    }
}

// ============================================================================
// TESTY
// ============================================================================
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_touch_point_size_and_alignment() {
        // Weryfikacja założeń o układzie pamięci
        assert_eq!(std::mem::size_of::<TouchPoint>(), 24);
        assert_eq!(std::mem::align_of::<TouchPoint>(), 8);
    }
    
    #[test]
    fn test_touch_point_distance() {
        let p1 = TouchPoint::new(0, 0.0, 0.0, 0);
        let p2 = TouchPoint::new(0, 3.0, 4.0, 0);
        
        let distance = p1.distance_to(&p2);
        assert!((distance - 5.0).abs() < 0.001);
    }
    
    #[test]
    fn test_touch_point_velocity() {
        let p1 = TouchPoint::new(0, 0.0, 0.0, 0);
        let p2 = TouchPoint::new(0, 100.0, 0.0, 1_000_000_000); // 1 sekunda później
        
        let velocity = p1.velocity_to(&p2);
        // 100 pikseli / 1 sekunda = 100 px/s
        assert!((velocity - 100.0).abs() < 1.0);
    }
    
    #[test]
    fn test_touch_action_from_android() {
        assert_eq!(TouchAction::from_android_action(0), Some(TouchAction::Down));
        assert_eq!(TouchAction::from_android_action(1), Some(TouchAction::Up));
        assert_eq!(TouchAction::from_android_action(2), Some(TouchAction::Move));
        assert_eq!(TouchAction::from_android_action(99), None);
    }
    
    #[test]
    fn test_touch_event_multitouch() {
        let point = TouchPoint::new(0, 100.0, 200.0, 0);
        let event = TouchEvent::new(point, TouchAction::Down, 0, 2);
        
        assert!(event.is_multitouch());
        assert!(event.is_primary());
    }
    
    #[test]
    fn test_repr_c_layout() {
        // Sprawdź że pola są w oczekiwanych offsetach
        use std::mem::offset_of;
        
        assert_eq!(offset_of!(TouchPoint, id), 0);
        assert_eq!(offset_of!(TouchPoint, x), 4);
        assert_eq!(offset_of!(TouchPoint, y), 8);
        assert_eq!(offset_of!(TouchPoint, timestamp), 16); // padding przed!
    }
}
