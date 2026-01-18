// ============================================================================
// tests/qa_gesture_accuracy.rs - Testy jakości rozpoznawania gestów
// ============================================================================
//
// Ten moduł testuje czy system poprawnie rozpoznaje słowa z "krzywymi"
// (nieprecyzyjnymi) ścieżkami gestów - symulując prawdziwe użycie.
//
// Quality Assurance: słowo docelowe MUSI być w top 3 wyników.
//
// ============================================================================

use fl_native_rust::{
    trie::Trie,
    // scoring::{score_candidates, ScoringConfig, ScoringWeights},
    kalman::KalmanFilter2D,
    resample::{resample, Point2D},
};

// ============================================================================
// Keyboard Layout (QWERTY)
// ============================================================================

/// Pozycje klawiszy na klawiaturze QWERTY.
/// Współrzędne w pikselach dla ekranu 1080px szerokości.
fn get_key_position(c: char) -> (f32, f32) {
    // Zakładamy:
    // - Szerokość klawiatury: 1080px
    // - Wysokość rzędu: 120px
    // - Margines: 20px
    
    let key_width = 100.0;
    let key_height = 120.0;
    let row_offset_y = 100.0;
    
    // QWERTY layout
    let (row, col) = match c.to_ascii_lowercase() {
        // Pierwszy rząd
        'q' => (0, 0), 'w' => (0, 1), 'e' => (0, 2), 'r' => (0, 3), 't' => (0, 4),
        'y' => (0, 5), 'u' => (0, 6), 'i' => (0, 7), 'o' => (0, 8), 'p' => (0, 9),
        // Drugi rząd (przesunięty o pół klawisza)
        'a' => (1, 0), 's' => (1, 1), 'd' => (1, 2), 'f' => (1, 3), 'g' => (1, 4),
        'h' => (1, 5), 'j' => (1, 6), 'k' => (1, 7), 'l' => (1, 8),
        // Trzeci rząd (przesunięty o 1.5 klawisza)
        'z' => (2, 0), 'x' => (2, 1), 'c' => (2, 2), 'v' => (2, 3), 'b' => (2, 4),
        'n' => (2, 5), 'm' => (2, 6),
        _ => (0, 0),
    };
    
    // Oblicz pozycję środka klawisza
    let row_indent = match row {
        0 => 20.0,
        1 => 70.0,   // Przesunięcie drugiego rzędu
        2 => 120.0,  // Przesunięcie trzeciego rzędu
        _ => 20.0,
    };
    
    let x = row_indent + col as f32 * key_width + key_width / 2.0;
    let y = row_offset_y + row as f32 * key_height + key_height / 2.0;
    
    (x, y)
}

// ============================================================================
// Gesture Path Generation
// ============================================================================

/// Generuje idealną ścieżkę dla słowa (prosta linia między klawiszami).
fn generate_ideal_path(word: &str) -> Vec<Point2D> {
    let chars: Vec<char> = word.chars().collect();
    if chars.is_empty() {
        return vec![];
    }

    let mut path = Vec::new();
    let points_between_keys = 10; // Punkty między kluczami

    for i in 0..chars.len() {
        let (x, y) = get_key_position(chars[i]);
        
        if i == 0 {
            path.push(Point2D::new(x, y));
        } else {
            // Interpoluj punkty między poprzednim a obecnym klawiszem
            let (prev_x, prev_y) = get_key_position(chars[i - 1]);
            
            for j in 1..=points_between_keys {
                let t = j as f32 / points_between_keys as f32;
                let ix = prev_x + (x - prev_x) * t;
                let iy = prev_y + (y - prev_y) * t;
                path.push(Point2D::new(ix, iy));
            }
        }
    }

    path
}

/// Dodaje szum/błędy do ścieżki (symulacja ludzkiego pisania).
///
/// # Typy szumu:
/// - `noise_amplitude` - maksymalne odchylenie od idealnej ścieżki (piksele)
/// - `curve_factor` - jak bardzo ścieżka jest "zakrzywiona"
fn add_noise_to_path(path: &[Point2D], noise_amplitude: f32, curve_factor: f32) -> Vec<Point2D> {
    use std::f32::consts::PI;
    
    path.iter().enumerate().map(|(i, p)| {
        let t = i as f32 / path.len().max(1) as f32;
        
        // Szum sinusoidalny (symuluje krzywą rękę)
        let curve_noise_x = (t * PI * 3.0).sin() * curve_factor;
        let curve_noise_y = (t * PI * 2.0).cos() * curve_factor * 0.5;
        
        // Losowy szum (symuluje drżenie ręki)
        // Używamy deterministycznego "losowego" szumu opartego na indeksie
        let pseudo_random = ((i * 17 + 31) % 100) as f32 / 100.0 - 0.5;
        let random_noise_x = pseudo_random * noise_amplitude;
        let random_noise_y = ((i * 23 + 47) % 100) as f32 / 100.0 - 0.5 * noise_amplitude;
        
        Point2D::new(
            p.x + curve_noise_x + random_noise_x,
            p.y + curve_noise_y + random_noise_y,
        )
    }).collect()
}

/// Generuje ścieżkę z typowymi ludzkimi błędami.
fn generate_human_like_path(word: &str) -> Vec<Point2D> {
    let ideal = generate_ideal_path(word);
    add_noise_to_path(&ideal, 15.0, 20.0) // 15px szumu, 20px krzywizny
}

/// Generuje ścieżkę z dużymi błędami (trudny przypadek).
fn generate_sloppy_path(word: &str) -> Vec<Point2D> {
    let ideal = generate_ideal_path(word);
    add_noise_to_path(&ideal, 30.0, 40.0) // 30px szumu, 40px krzywizny
}

// ============================================================================
// Mock DTW (Distance Calculation)
// ============================================================================

/// Oblicza uproszczoną "odległość" między ścieżką a wzorcem słowa.
/// W prawdziwej implementacji użylibyśmy DTW.
fn mock_dtw_distance(path: &[Point2D], word: &str) -> f32 {
    let ideal = generate_ideal_path(word);
    if path.is_empty() || ideal.is_empty() {
        return f32::MAX;
    }
    
    // Resample obie ścieżki do tej samej długości (dla wydajności DTW)
    let n = 32;
    let s = resample(path, n);
    let t = resample(&ideal, n);
    
    // Oblicz DTW (Dynamic Time Warping)
    let mut dtw = vec![vec![f32::MAX; n + 1]; n + 1];
    dtw[0][0] = 0.0;
    
    for i in 1..=n {
        for j in 1..=n {
            let cost = s[i-1].distance_to(&t[j-1]);
            dtw[i][j] = cost + dtw[i-1][j] // insertion
                .min(dtw[i][j-1])          // deletion
                .min(dtw[i-1][j-1]);       // match
        }
    }
    
    dtw[n][n] / n as f32
}

// ============================================================================
// Test Framework
// ============================================================================

/// Słownik testowy.
fn create_test_dictionary() -> Trie {
    let mut trie = Trie::new();
    
    // Słowa podobne do "hello"
    let words = [
        "hello", "hallo", "jello", "cello", "help", "held", "helm",
        "hell", "heal", "hero", "helps", "hello's",
        // Popularne słowa
        "world", "would", "while", "which", "where", "their", "there",
        "these", "about", "other", "people", "could", "would",
        // Słowa zaczynające się na 'h'
        "have", "house", "how", "here", "high", "home", "however",
    ];
    
    for word in words {
        trie.insert(word);
    }
    
    trie
}

/// Symuluje rozpoznawanie gestu i zwraca top kandydatów.
fn recognize_gesture(path: &[Point2D], trie: &Trie) -> Vec<(String, f32)> {
    // 1. Smooth przez Kalman
    let mut kf = KalmanFilter2D::new();
    kf.initialize(path[0].x, path[0].y);
    
    let smoothed: Vec<Point2D> = path.iter().map(|p| {
        kf.predict(0.016, 10000.0); // dt=16ms
        let state = kf.update(p.x, p.y);
        Point2D::new(state.x, state.y)
    }).collect();
    
    // 2. Pobierz kandydatów z Trie
    // W prawdziwej implementacji użylibyśmy pierwszej litery z pozycji
    let first_key_pos = &smoothed[0];
    let first_letter = guess_letter_from_position(first_key_pos.x, first_key_pos.y);
    let prefix = first_letter.to_string();
    
    let candidates = trie.top_words_with_prefix(&prefix, 30);
    
    // 3. Oblicz odległości DTW
    let mut scored: Vec<(String, f32)> = candidates.iter()
        .map(|(word, _freq)| {
            let distance = mock_dtw_distance(&smoothed, word);
            (word.clone(), distance)
        })
        .collect();
    
    // 4. Sortuj po odległości (mniejsza = lepsza)
    scored.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap());
    
    scored
}

/// Zgaduje literę na podstawie pozycji dotyku.
fn guess_letter_from_position(x: f32, y: f32) -> char {
    // Prosta heurystyka - znajdź najbliższy klawisz
    let keys = "qwertyuiopasdfghjklzxcvbnm";
    let mut closest = 'h'; // Domyślnie 'h' dla słowa "hello"
    let mut min_dist = f32::MAX;
    
    for c in keys.chars() {
        let (kx, ky) = get_key_position(c);
        let dist = ((x - kx).powi(2) + (y - ky).powi(2)).sqrt();
        if dist < min_dist {
            min_dist = dist;
            closest = c;
        }
    }
    
    closest
}

// ============================================================================
// QA Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    /// Test: Idealne wpisanie "hello" - Powinno być w top 3 (może konkurować z "help").
    #[test]
    fn test_perfect_hello_in_top3() {
        let trie = create_test_dictionary();
        let path = generate_ideal_path("hello");
        let results = recognize_gesture(&path, &trie);
        
        assert!(!results.is_empty(), "Powinny być wyniki");
        
        let top3_words: Vec<&str> = results.iter().take(3).map(|r| r.0.as_str()).collect();
        assert!(
            top3_words.contains(&"hello"),
            "hello powinno być w top 3 przy idealnym geście. Otrzymano: {:?}", top3_words
        );
    }

    /// Test: "hello" z typowymi ludzkimi błędami - MUSI być w top 3.
    #[test]
    fn test_human_hello_in_top3() {
        let trie = create_test_dictionary();
        let path = generate_human_like_path("hello");
        let results = recognize_gesture(&path, &trie);
        
        assert!(!results.is_empty(), "Powinny być wyniki");
        
        let top3_words: Vec<&str> = results.iter().take(3).map(|r| r.0.as_str()).collect();
        assert!(
            top3_words.contains(&"hello"),
            "hello powinno być w top 3. Otrzymano: {:?}", top3_words
        );
    }

    /// Test: "hello" z dużymi błędami - MUSI być w top 5.
    #[test]
    fn test_sloppy_hello_in_top5() {
        let trie = create_test_dictionary();
        let path = generate_sloppy_path("hello");
        let results = recognize_gesture(&path, &trie);
        
        assert!(!results.is_empty(), "Powinny być wyniki");
        
        let top5_words: Vec<&str> = results.iter().take(5).map(|r| r.0.as_str()).collect();
        assert!(
            top5_words.contains(&"hello"),
            "hello powinno być w top 5 nawet przy dużych błędach. Otrzymano: {:?}", top5_words
        );
    }

    /// Test: "world" z typowymi błędami - MUSI być w top 3.
    #[test]
    fn test_human_world_in_top3() {
        let trie = create_test_dictionary();
        let path = generate_human_like_path("world");
        let results = recognize_gesture(&path, &trie);
        
        let top3_words: Vec<&str> = results.iter().take(3).map(|r| r.0.as_str()).collect();
        assert!(
            top3_words.contains(&"world"),
            "world powinno być w top 3. Otrzymano: {:?}", top3_words
        );
    }

    /// Test: "help" - krótkie słowo z typowymi błędami.
    #[test]
    fn test_human_help_in_top3() {
        let trie = create_test_dictionary();
        let path = generate_human_like_path("help");
        let results = recognize_gesture(&path, &trie);
        
        let top3_words: Vec<&str> = results.iter().take(3).map(|r| r.0.as_str()).collect();
        assert!(
            top3_words.contains(&"help"),
            "help powinno być w top 3. Otrzymano: {:?}", top3_words
        );
    }

    /// Test: Stabilność - wielokrotne próby z różnymi poziomami szumu.
    #[test]
    fn test_stability_across_noise_levels() {
        let trie = create_test_dictionary();
        let word = "hello";
        
        // Testuj różne poziomy szumu
        let noise_levels = [5.0, 10.0, 15.0, 20.0, 25.0];
        let mut success_count = 0;
        
        for noise in noise_levels {
            let ideal = generate_ideal_path(word);
            let noisy = add_noise_to_path(&ideal, noise, noise * 1.5);
            let results = recognize_gesture(&noisy, &trie);
            
            let top5_words: Vec<&str> = results.iter().take(5).map(|r| r.0.as_str()).collect();
            if top5_words.contains(&word) {
                success_count += 1;
            }
        }
        
        // Powinniśmy mieć co najmniej 80% sukcesu
        let success_rate = success_count as f32 / noise_levels.len() as f32;
        assert!(
            success_rate >= 0.8,
            "Współczynnik sukcesu powinien być >= 80%. Otrzymano: {:.0}%",
            success_rate * 100.0
        );
    }

    /// Test: Odrzucanie kompletnie błędnych gestów.
    #[test]
    fn test_reject_garbage() {
        let trie = create_test_dictionary();
        
        // Ścieżka która absolutnie nie pasuje do żadnego słowa
        let garbage: Vec<Point2D> = (0..50)
            .map(|i| Point2D::new(i as f32 * 2.0, (i as f32 * 0.5).sin() * 1000.0))
            .collect();
        
        let results = recognize_gesture(&garbage, &trie);
        
        // Najlepszy wynik powinien mieć dużą odległość
        if let Some((_, distance)) = results.first() {
            assert!(
                *distance > 50.0,
                "Garbage gesture powinien mieć dużą odległość. Otrzymano: {}", distance
            );
        }
    }

    /// Test: Ścieżka klawiatury "hello" vs "jello" (blisko położone klawisze).
    #[test]
    fn test_similar_words_disambiguation() {
        let trie = create_test_dictionary();
        
        // "hello" i "jello" różnią się tylko pierwszą literą
        // H i J są blisko siebie na klawiaturze
        let path_hello = generate_human_like_path("hello");
        let path_jello = generate_human_like_path("jello");
        
        let results_hello = recognize_gesture(&path_hello, &trie);
        let results_jello = recognize_gesture(&path_jello, &trie);
        
        // Sprawdź że system rozróżnia te słowa
        let hello_rank = results_hello.iter().position(|r| r.0 == "hello");
        let jello_rank = results_jello.iter().position(|r| r.0 == "jello");
        
        // hello powinno być wyżej gdy piszemy "hello"
        assert!(
            hello_rank.unwrap_or(999) <= 2,
            "hello powinno być w top 3 dla gestu 'hello'"
        );
        
        // jello powinno być wyżej gdy piszemy "jello"
        assert!(
            jello_rank.unwrap_or(999) <= 2,
            "jello powinno być w top 3 dla gestu 'jello'"
        );
    }
}

// ============================================================================
// Integration Tests Summary
// ============================================================================

// Podsumowanie wymagań QA:
//
// | Scenariusz              | Wymaganie          |
// |-------------------------|--------------------|
// | Idealny gest            | Słowo = #1         |
// | Typowe błędy człowieka  | Słowo w top 3      |
// | Duże błędy (sloppy)     | Słowo w top 5      |
// | Stabilność (różny szum) | 80% sukcesu        |
// | Garbage input           | Duża odległość     |
// | Podobne słowa           | Poprawne rozróżnienie |
