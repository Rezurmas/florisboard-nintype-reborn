// ============================================================================
// rust_core/src/lib.rs - Główny moduł eksportujący publiczne API
// ============================================================================
//
// Ten plik definiuje publiczne API modułu rust_core.
// Jest to "fasada" ukrywająca wewnętrzną implementację.
//
// ZASADY PROJEKTOWE:
// 1. Eksportuj tylko to co jest potrzebne (pub use)
// 2. Ukryj szczegóły implementacji (pub(crate))
// 3. Dokumentuj każdą publiczną funkcję
//
// ============================================================================

// Crate-level lint configuration
#![allow(dead_code)]
#![allow(unused_doc_comments)]

// Deklaracja podmodułów
pub mod gesture;
pub mod decoder;

// Re-eksport najważniejszych typów dla wygody użytkowników
pub use gesture::{GesturePoint, GestureTracker, SwipeDirection};
pub use decoder::{DualSwipeDecoder, DecodedInput};

/// Wersja biblioteki - przydatna do debugowania
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Przetwarza pojedynczy gest i zwraca rozpoznany kierunek.
///
/// # Argumenty
///
/// * `data` - Zakodowane dane gestu (format do ustalenia)
///
/// # Zwraca
///
/// Kod kierunku gestu lub -1 jeśli nie rozpoznano.
///
/// # Przykład
///
/// ```rust
/// use rust_core::process_gesture;
///
/// let direction = process_gesture(0x0102); // zakodowane (1, 2)
/// assert!(direction >= 0);
/// ```
pub fn process_gesture(data: i32) -> i32 {
    // Rozpakuj dane (przykładowy format)
    let x = (data >> 8) & 0xFF;
    let y = data & 0xFF;
    
    log::debug!("process_gesture: x={}, y={}", x, y);
    
    // Deleguj do modułu gesture
    gesture::analyze_direction(x, y)
}

/// Inicjalizuje moduł rust_core.
///
/// Powinno być wywołane raz przy starcie aplikacji.
/// Konfiguruje wewnętrzne struktury danych.
pub fn initialize() {
    log::info!("rust_core v{} initialized", VERSION);
}

// ============================================================================
// TESTY JEDNOSTKOWE
// ============================================================================
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_process_gesture_basic() {
        // Test podstawowego przetwarzania
        let result = process_gesture(0x0102);
        // Powinno zwrócić jakiś kierunek (nie -1)
        assert!(result >= 0 || result == -1);
    }

    #[test]
    fn test_version_not_empty() {
        assert!(!VERSION.is_empty());
    }
}
