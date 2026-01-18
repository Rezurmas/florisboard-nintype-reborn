// ============================================================================
// key_layout.rs - Przechowywanie pozycji klawiszy dla DTW
// ============================================================================
//
// Ten moduł przechowuje współrzędne środków klawiszy klawiatury.
// Dane są przekazywane z Kotlin przez JNI i używane do obliczania
// idealnych ścieżek gestów dla algorytmu DTW.
//
// ============================================================================

use std::collections::HashMap;
use std::sync::{RwLock, LazyLock};

/// Globalny layout klawiszy (thread-safe, lazy initialized).
pub static KEY_LAYOUT: LazyLock<RwLock<KeyLayout>> = 
    LazyLock::new(|| RwLock::new(KeyLayout::empty()));

/// Struktura przechowująca pozycje klawiszy.
#[derive(Debug, Clone)]
pub struct KeyLayout {
    /// Mapa: litera (lowercase) -> (x, y) środka klawisza
    keys: HashMap<char, (f32, f32)>,
    
    /// Szerokość klawiatury (piksele)
    pub width: f32,
    
    /// Wysokość klawiatury (piksele)
    pub height: f32,
    
    /// Czy layout został zainicjalizowany?
    pub initialized: bool,
}

impl KeyLayout {
    /// Pusty layout (przed inicjalizacją).
    pub fn empty() -> Self {
        Self {
            keys: HashMap::new(),
            width: 0.0,
            height: 0.0,
            initialized: false,
        }
    }
    
    /// Tworzy nowy layout z pozycjami klawiszy.
    pub fn new(keys: HashMap<char, (f32, f32)>, width: f32, height: f32) -> Self {
        Self {
            keys,
            width,
            height,
            initialized: true,
        }
    }
    
    /// Pobiera pozycję klawisza.
    #[inline]
    pub fn get_key_position(&self, key: char) -> Option<(f32, f32)> {
        self.keys.get(&key.to_ascii_lowercase()).copied()
    }
    
    /// Sprawdza czy klawisz istnieje.
    #[inline]
    pub fn has_key(&self, key: char) -> bool {
        self.keys.contains_key(&key.to_ascii_lowercase())
    }
    
    /// Liczba klawiszy.
    #[inline]
    pub fn key_count(&self) -> usize {
        self.keys.len()
    }
    
    /// Iteruje po wszystkich klawiszach.
    pub fn iter(&self) -> impl Iterator<Item = (&char, &(f32, f32))> {
        self.keys.iter()
    }
}

// ============================================================================
// API Publiczne (thread-safe)
// ============================================================================

/// Ustawia globalny layout klawiszy.
///
/// Wywoływane z Kotlin gdy:
/// - Klawiatura jest pierwszy raz wyświetlana
/// - Zmienia się rozmiar (rotacja ekranu)
/// - Zmienia się layout językowy
///
/// # Argumenty
///
/// * `keys` - mapa litera -> (x, y)
/// * `width` - szerokość klawiatury
/// * `height` - wysokość klawiatury
pub fn set_key_layout(keys: HashMap<char, (f32, f32)>, width: f32, height: f32) {
    let new_layout = KeyLayout::new(keys, width, height);
    
    if let Ok(mut layout) = KEY_LAYOUT.write() {
        *layout = new_layout;
    }
}

/// Pobiera pozycję klawisza z globalnego layoutu.
///
/// Thread-safe - wiele wątków może czytać jednocześnie.
#[inline]
pub fn get_key_position(key: char) -> Option<(f32, f32)> {
    KEY_LAYOUT.read().ok()?.get_key_position(key)
}

/// Sprawdza czy layout został zainicjalizowany.
#[inline]
pub fn is_layout_initialized() -> bool {
    KEY_LAYOUT.read().map(|l| l.initialized).unwrap_or(false)
}

/// Generuje idealną ścieżkę dla słowa na podstawie pozycji klawiszy.
///
/// Używane przez DTW do porównywania gestu z wzorcem słowa.
///
/// # Argumenty
///
/// * `word` - słowo do wygenerowania ścieżki
///
/// # Zwraca
///
/// Wektor punktów (x, y) reprezentujący idealną ścieżkę przez środki klawiszy.
/// Zwraca pusty wektor jeśli layout nie jest zainicjalizowany lub słowo
/// zawiera nieznane znaki.
pub fn generate_ideal_path(word: &str) -> Vec<(f32, f32)> {
    let layout = match KEY_LAYOUT.read() {
        Ok(l) => l,
        Err(_) => return vec![],
    };
    
    if !layout.initialized {
        return vec![];
    }
    
    let mut path = Vec::with_capacity(word.len());
    
    for ch in word.chars() {
        if let Some(pos) = layout.get_key_position(ch) {
            path.push(pos);
        } else {
            // Nieznany znak - zwróć pustą ścieżkę
            return vec![];
        }
    }
    
    path
}

/// Generuje rozszerzoną ścieżkę z punktami interpolowanymi między klawiszami.
///
/// # Argumenty
///
/// * `word` - słowo do wygenerowania ścieżki
/// * `points_between` - liczba punktów między kluczami (typowo 5-10)
pub fn generate_interpolated_path(word: &str, points_between: usize) -> Vec<(f32, f32)> {
    let key_positions = generate_ideal_path(word);
    
    if key_positions.len() < 2 {
        return key_positions;
    }
    
    let mut path = Vec::with_capacity(key_positions.len() * (points_between + 1));
    
    for i in 0..key_positions.len() {
        let (x, y) = key_positions[i];
        
        if i == 0 {
            path.push((x, y));
        } else {
            let (prev_x, prev_y) = key_positions[i - 1];
            
            // Interpoluj punkty między poprzednim a obecnym klawiszem
            for j in 1..=points_between {
                let t = j as f32 / points_between as f32;
                let ix = prev_x + (x - prev_x) * t;
                let iy = prev_y + (y - prev_y) * t;
                path.push((ix, iy));
            }
        }
    }
    
    path
}

// ============================================================================
// Testy
// ============================================================================
#[cfg(test)]
mod tests {
    use super::*;
    
    fn create_test_layout() -> HashMap<char, (f32, f32)> {
        let mut keys = HashMap::new();
        // QWERTY row 1
        keys.insert('q', (50.0, 100.0));
        keys.insert('w', (150.0, 100.0));
        keys.insert('e', (250.0, 100.0));
        keys.insert('r', (350.0, 100.0));
        keys.insert('t', (450.0, 100.0));
        // ... pozostałe
        keys.insert('h', (550.0, 200.0));
        keys.insert('l', (850.0, 200.0));
        keys.insert('o', (850.0, 100.0));
        keys
    }
    
    #[test]
    fn test_key_layout_basic() {
        let keys = create_test_layout();
        let layout = KeyLayout::new(keys, 1080.0, 400.0);
        
        assert!(layout.initialized);
        assert_eq!(layout.get_key_position('q'), Some((50.0, 100.0)));
        assert_eq!(layout.get_key_position('Q'), Some((50.0, 100.0))); // Case insensitive
        assert_eq!(layout.get_key_position('z'), None);
    }
    
    #[test]
    fn test_generate_ideal_path() {
        let keys = create_test_layout();
        set_key_layout(keys, 1080.0, 400.0);
        
        let path = generate_ideal_path("hello");
        // "hello" = h, e, l, l, o
        assert_eq!(path.len(), 5);
    }
    
    #[test]
    fn test_generate_interpolated_path() {
        let keys = create_test_layout();
        set_key_layout(keys, 1080.0, 400.0);
        
        let path = generate_interpolated_path("he", 5);
        // "he" = h, e -> 1 punkt początkowy + 5 interpolowanych = 6
        assert_eq!(path.len(), 6);
    }
}
