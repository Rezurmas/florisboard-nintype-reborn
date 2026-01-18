// ============================================================================
// rust_core/src/decoder.rs - Dekoder gestów dual-swipe
// ============================================================================
//
// Ten moduł implementuje logikę dekodowania gestów dual-swipe:
// - Dwa palce przesuwane jednocześnie
// - Każda kombinacja kierunków mapuje się na znak/akcję
//
// KONCEPCJA DUAL-SWIPE:
// =====================
//
//   Lewy palec    Prawy palec    Wynik
//   ─────────────────────────────────────
//   → (Right)     → (Right)      'a'
//   → (Right)     ↑ (Up)         'b'
//   → (Right)     ↓ (Down)       'c'
//   ↑ (Up)        → (Right)      'd'
//   ...itd.
//
// To daje 8×8 = 64 możliwe kombinacje na jedną "warstwę".
// Z modyfikatorami (shift, alt) można obsłużyć cały alfabet + symbole.
//
// ============================================================================

use log::{debug, info};
use crate::gesture::SwipeDirection;

/// Wynik dekodowania dual-swipe.
#[derive(Debug, Clone, PartialEq)]  // Usunięto Eq - f32 nie implementuje Eq (przez NaN)
pub struct DecodedInput {
    /// Zdekodowany znak (jeśli rozpoznano)
    pub character: Option<char>,
    /// Kod akcji specjalnej (jeśli nie jest to znak)
    pub action_code: Option<ActionCode>,
    /// Czy shift był aktywny
    pub shift: bool,
    /// Pewność dekodowania (0.0 - 1.0)
    pub confidence: f32,
}

impl DecodedInput {
    /// Tworzy wynik z rozpoznanym znakiem.
    pub fn character(c: char, confidence: f32) -> Self {
        Self {
            character: Some(c),
            action_code: None,
            shift: c.is_uppercase(),
            confidence,
        }
    }

    /// Tworzy wynik z akcją specjalną.
    pub fn action(code: ActionCode, confidence: f32) -> Self {
        Self {
            character: None,
            action_code: Some(code),
            shift: false,
            confidence,
        }
    }

    /// Tworzy pusty wynik (nie rozpoznano).
    pub fn none() -> Self {
        Self {
            character: None,
            action_code: None,
            shift: false,
            confidence: 0.0,
        }
    }

    /// Czy udało się coś zdekodować?
    pub fn is_valid(&self) -> bool {
        self.character.is_some() || self.action_code.is_some()
    }
}

/// Kody akcji specjalnych (nie-znaki).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum ActionCode {
    /// Backspace - usuń poprzedni znak
    Backspace = 1,
    /// Enter - nowa linia
    Enter = 2,
    /// Space - spacja
    Space = 3,
    /// Shift - przełącz wielkość liter
    Shift = 4,
    /// Symbol layer - przełącz na symbole
    Symbols = 5,
    /// Tab - tabulacja
    Tab = 6,
    /// Delete - usuń następny znak
    Delete = 7,
    /// Cursor left
    CursorLeft = 8,
    /// Cursor right
    CursorRight = 9,
}

/// Dekoder gestów dual-swipe.
///
/// Mapuje kombinacje dwóch kierunków swipe na znaki lub akcje.
#[derive(Debug)]
pub struct DualSwipeDecoder {
    /// Aktualna warstwa (0 = litery, 1 = cyfry, 2 = symbole)
    current_layer: u8,
    /// Czy shift jest aktywny
    shift_active: bool,
    /// Tabela mapowania dla warstwy 0 (litery)
    letter_map: [[char; 8]; 8],
}

impl Default for DualSwipeDecoder {
    fn default() -> Self {
        Self::new()
    }
}

impl DualSwipeDecoder {
    /// Tworzy nowy dekoder z domyślnym mapowaniem.
    pub fn new() -> Self {
        // Inicjalizacja tabeli mapowania liter
        // Układ zoptymalizowany pod częstość użycia w języku polskim/angielskim
        //
        // Indeksy: [lewy_kierunek][prawy_kierunek]
        // Kierunki: 0=None, 1=Up, 2=Right, 3=Down, 4=Left, 5=UpRight, 6=DownRight, 7=DownLeft, 8=UpLeft
        // Ale używamy 0-7 więc mapujemy: None→0, Up→1, Right→2, Down→3, Left→4, UpRight→5, DownRight→6, DownLeft→7
        let letter_map = [
            // Lewy = None (tap?)
            [' ', 'a', 'b', 'c', 'd', 'e', 'f', 'g'],
            // Lewy = Up
            ['h', 'i', 'j', 'k', 'l', 'm', 'n', 'o'],
            // Lewy = Right
            ['p', 'q', 'r', 's', 't', 'u', 'v', 'w'],
            // Lewy = Down
            ['x', 'y', 'z', '1', '2', '3', '4', '5'],
            // Lewy = Left
            ['6', '7', '8', '9', '0', '.', ',', '!'],
            // Lewy = UpRight
            ['?', '@', '#', '$', '%', '&', '*', '('],
            // Lewy = DownRight
            [')', '-', '+', '=', '[', ']', '{', '}'],
            // Lewy = DownLeft
            ['/', '\\', '|', ':', ';', '"', '\'', '`'],
        ];

        Self {
            current_layer: 0,
            shift_active: false,
            letter_map,
        }
    }

    /// Dekoduje kombinację dwóch kierunków swipe.
    ///
    /// # Argumenty
    ///
    /// * `left` - Kierunek swipe lewego palca
    /// * `right` - Kierunek swipe prawego palca
    ///
    /// # Zwraca
    ///
    /// `DecodedInput` z rozpoznanym znakiem lub akcją.
    pub fn decode(&self, left: SwipeDirection, right: SwipeDirection) -> DecodedInput {
        debug!("DualSwipeDecoder: decode left={:?}, right={:?}", left, right);

        // Konwertuj kierunki na indeksy (0-7)
        let left_idx = self.direction_to_index(left);
        let right_idx = self.direction_to_index(right);

        // Sprawdź czy to akcja specjalna
        if let Some(action) = self.check_special_action(left, right) {
            info!("DualSwipeDecoder: special action {:?}", action);
            return DecodedInput::action(action, 1.0);
        }

        // Pobierz znak z tabeli
        let mut c = self.letter_map[left_idx][right_idx];

        // Zastosuj shift jeśli aktywny
        if self.shift_active && c.is_alphabetic() {
            c = c.to_ascii_uppercase();
        }

        debug!("DualSwipeDecoder: decoded '{}' (shift={})", c, self.shift_active);
        DecodedInput::character(c, 1.0)
    }

    /// Dekoduje z surowych kodów kierunków (dla JNI).
    pub fn decode_from_codes(&self, left_code: i32, right_code: i32) -> DecodedInput {
        let left = SwipeDirection::from_code(left_code).unwrap_or(SwipeDirection::None);
        let right = SwipeDirection::from_code(right_code).unwrap_or(SwipeDirection::None);
        self.decode(left, right)
    }

    /// Włącza/wyłącza shift.
    pub fn set_shift(&mut self, active: bool) {
        self.shift_active = active;
        debug!("DualSwipeDecoder: shift = {}", active);
    }

    /// Przełącza shift.
    pub fn toggle_shift(&mut self) {
        self.shift_active = !self.shift_active;
    }

    /// Zmienia warstwę (litery/cyfry/symbole).
    pub fn set_layer(&mut self, layer: u8) {
        self.current_layer = layer.min(2);
        debug!("DualSwipeDecoder: layer = {}", self.current_layer);
    }

    /// Konwertuje kierunek na indeks tabeli (0-7).
    fn direction_to_index(&self, dir: SwipeDirection) -> usize {
        match dir {
            SwipeDirection::None => 0,
            SwipeDirection::Up => 1,
            SwipeDirection::Right => 2,
            SwipeDirection::Down => 3,
            SwipeDirection::Left => 4,
            SwipeDirection::UpRight => 5,
            SwipeDirection::DownRight => 6,
            SwipeDirection::DownLeft => 7,
            SwipeDirection::UpLeft => 0, // Mapuj na None (lub osobny indeks)
        }
    }

    /// Sprawdza czy kombinacja to akcja specjalna.
    fn check_special_action(&self, left: SwipeDirection, right: SwipeDirection) -> Option<ActionCode> {
        // Przykładowe mapowanie akcji specjalnych:
        // Oba w lewo = Backspace
        // Oba w prawo = Space
        // Oba w górę = Shift
        // Oba w dół = Enter

        if left == right {
            match left {
                SwipeDirection::Left => Some(ActionCode::Backspace),
                SwipeDirection::Right => Some(ActionCode::Space),
                SwipeDirection::Up => Some(ActionCode::Shift),
                SwipeDirection::Down => Some(ActionCode::Enter),
                _ => None,
            }
        } else {
            None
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
    fn test_decoded_input_character() {
        let input = DecodedInput::character('a', 0.9);
        assert!(input.is_valid());
        assert_eq!(input.character, Some('a'));
        assert!(!input.shift);
    }

    #[test]
    fn test_decoded_input_action() {
        let input = DecodedInput::action(ActionCode::Backspace, 1.0);
        assert!(input.is_valid());
        assert_eq!(input.action_code, Some(ActionCode::Backspace));
    }

    #[test]
    fn test_decoder_basic() {
        let decoder = DualSwipeDecoder::new();
        
        // Up + Right powinno dać 'j' (indeks [1][2])
        let result = decoder.decode(SwipeDirection::Up, SwipeDirection::Right);
        assert!(result.is_valid());
        assert_eq!(result.character, Some('j'));
    }

    #[test]
    fn test_decoder_special_actions() {
        let decoder = DualSwipeDecoder::new();
        
        // Oba w lewo = Backspace
        let result = decoder.decode(SwipeDirection::Left, SwipeDirection::Left);
        assert_eq!(result.action_code, Some(ActionCode::Backspace));
        
        // Oba w prawo = Space
        let result = decoder.decode(SwipeDirection::Right, SwipeDirection::Right);
        assert_eq!(result.action_code, Some(ActionCode::Space));
    }

    #[test]
    fn test_decoder_with_shift() {
        let mut decoder = DualSwipeDecoder::new();
        decoder.set_shift(true);
        
        let result = decoder.decode(SwipeDirection::Up, SwipeDirection::Right);
        assert_eq!(result.character, Some('J')); // Uppercase
    }

    #[test]
    fn test_decode_from_codes() {
        let decoder = DualSwipeDecoder::new();
        
        // Up=1, Right=2
        let result = decoder.decode_from_codes(1, 2);
        assert!(result.is_valid());
    }
}
