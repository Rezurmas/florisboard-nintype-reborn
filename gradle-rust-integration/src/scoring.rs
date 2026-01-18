// ============================================================================
// scoring.rs - System wagowy dla predykcji słów
// ============================================================================
//
// Ten moduł implementuje funkcję calculate_score, która łączy różne sygnały
// (kształt gestu, długość słowa, frekwencja) w jeden wynik dopasowania.
//
// ============================================================================

/// ============================================================================
/// # Probability Mass Function (PMF) w Kontekście Predykcji Tekstu
/// ============================================================================
///
/// ## Co to jest PMF?
///
/// **Probability Mass Function** (funkcja masy prawdopodobieństwa) to funkcja
/// która przypisuje prawdopodobieństwo każdemu możliwemu wynikowi dyskretnej
/// zmiennej losowej.
///
/// Dla zbioru słów ${w_1, w_2, ..., w_n}$:
///
/// $$P(W = w_i) = p_i, \quad \sum_{i=1}^{n} p_i = 1$$
///
/// ## Zastosowanie w predykcji tekstu
///
/// W kontekście klawiatury, PMF modeluje rozkład prawdopodobieństwa słów:
///
/// ```text
/// P(słowo | kontekst, gest) = ?
///
/// Przykład dla prefiksu "pro":
/// ┌───────────────────────────────────────────────────────────┐
/// │ Słowo       │ P(słowo)    │ Skumulowane │ Interpretacja  │
/// ├─────────────┼─────────────┼─────────────┼────────────────┤
/// │ probably    │ 0.25        │ 0.25        │ 25%            │
/// │ problem     │ 0.20        │ 0.45        │ 45%            │
/// │ program     │ 0.18        │ 0.63        │ 63%            │
/// │ project     │ 0.15        │ 0.78        │ 78%            │
/// │ provide     │ 0.10        │ 0.88        │ 88%            │
/// │ (pozostałe) │ 0.12        │ 1.00        │ 100%           │
/// └───────────────────────────────────────────────────────────┘
///
/// Suma = 1.0 (prawdopodobieństwa muszą sumować się do 1)
/// ```
///
/// ## Właściwości PMF dla naszego systemu:
///
/// ### 1. Normalizacja
///
/// Suma wszystkich prawdopodobieństw = 1:
/// $$\sum_{w \in \text{słownik}} P(w | \text{gest}) = 1$$
///
/// Dzięki temu możemy interpretować wyniki jako pewność (confidence).
///
/// ### 2. Bayesowska kombinacja sygnałów
///
/// Łączymy różne źródła informacji:
///
/// $$P(w | \text{gest}) \propto P(\text{gest} | w) \cdot P(w)$$
///
/// Gdzie:
/// - $P(\text{gest} | w)$ — jak dobrze gest pasuje do słowa (DTW score)
/// - $P(w)$ — prior: częstość słowa w języku (n-gram frequency)
///
/// ### 3. Log-probability trick
///
/// Mnożenie małych prawdopodobieństw → underflow (0.0001 × 0.0001 = 0)
/// Rozwiązanie: pracujemy z logarytmami:
///
/// $$\log P(w | \text{gest}) = \log P(\text{gest} | w) + \log P(w) + C$$
///
/// Dodawanie zamiast mnożenia jest numerycznie stabilne.
///
/// ### 4. Softmax dla normalizacji
///
/// Aby zamienić surowe wyniki (scores) na PMF, używamy softmax:
///
/// $$P(w_i) = \frac{e^{s_i}}{\sum_j e^{s_j}}$$
///
/// Gdzie $s_i$ to wynik dla słowa $w_i$.
///
/// ## Jak nasz system wagowy implementuje PMF?
///
/// ```text
/// 1. Dla każdego kandydata obliczamy surowy wynik:
///    score = w_shape × shape_score + w_length × length_score + w_freq × freq_score
///
/// 2. Normalizujemy przez softmax:
///    probability = softmax(scores)
///
/// 3. Sortujemy malejąco i zwracamy top-N
/// ```
///
/// ## Dlaczego to działa?
///
/// - **Shape score** (DTW): Karze słowa których trajektoria nie pasuje do gestu
/// - **Length score**: Preferuje słowa o długości zbliżonej do długości gestu
/// - **Frequency score**: Faworyzuje częste słowa (prior językowy)
///
/// Kombinacja tych sygnałów daje rozkład prawdopodobieństwa który
/// odzwierciedla zarówno to co użytkownik narysował (likelihood),
/// jak i to czego statystycznie oczekujemy (prior).
///
// ============================================================================

use std::f32;

/// Wynik dopasowania słowa.
#[derive(Debug, Clone, PartialEq)]
pub struct WordScore {
    /// Słowo
    pub word: String,
    /// Wynik końcowy (im wyższy, tym lepsze dopasowanie)
    pub final_score: f32,
    /// Składowa kształtu (DTW)
    pub shape_score: f32,
    /// Składowa długości
    pub length_score: f32,
    /// Składowa częstotliwości
    pub frequency_score: f32,
    /// Prawdopodobieństwo (po softmax)
    pub probability: f32,
}

impl WordScore {
    pub fn new(word: &str) -> Self {
        Self {
            word: word.to_string(),
            final_score: 0.0,
            shape_score: 0.0,
            length_score: 0.0,
            frequency_score: 0.0,
            probability: 0.0,
        }
    }
}

/// Wagi dla różnych składowych scoringu.
///
/// Wagi są normalizowane tak aby sumowały się do 1.
#[derive(Debug, Clone, Copy)]
pub struct ScoringWeights {
    /// Waga dopasowania kształtu (DTW distance)
    /// Domyślnie: 0.5 (50% ważności)
    pub shape: f32,
    
    /// Waga dopasowania długości słowa
    /// Domyślnie: 0.2 (20% ważności)
    pub length: f32,
    
    /// Waga częstotliwości użycia słowa
    /// Domyślnie: 0.3 (30% ważności)
    pub frequency: f32,
}

impl Default for ScoringWeights {
    fn default() -> Self {
        Self {
            shape: 0.5,
            length: 0.2,
            frequency: 0.3,
        }
    }
}

impl ScoringWeights {
    /// Tworzy nowe wagi i normalizuje je do sumy 1.
    pub fn new(shape: f32, length: f32, frequency: f32) -> Self {
        let total = shape + length + frequency;
        if total.abs() < f32::EPSILON {
            return Self::default();
        }
        Self {
            shape: shape / total,
            length: length / total,
            frequency: frequency / total,
        }
    }
    
    /// Wagi zbalansowane (równy wpływ każdej składowej).
    pub fn balanced() -> Self {
        Self::new(1.0, 1.0, 1.0)
    }
    
    /// Wagi faworyzujące kształt (dla precyzyjnych gestów).
    pub fn shape_heavy() -> Self {
        Self::new(0.7, 0.1, 0.2)
    }
    
    /// Wagi faworyzujące frekwencję (dla szybkiego pisania).
    pub fn frequency_heavy() -> Self {
        Self::new(0.3, 0.2, 0.5)
    }
}

/// Konfiguracja systemu scoringu.
#[derive(Debug, Clone)]
pub struct ScoringConfig {
    /// Wagi składowych
    pub weights: ScoringWeights,
    
    /// Temperatura softmax (wyższa = bardziej "flat" rozkład)
    /// T < 1: wyostrza różnice (winner-take-all)
    /// T > 1: wyrównuje prawdopodobieństwa
    pub softmax_temperature: f32,
    
    /// Maksymalna odległość DTW (powyżej tej wartości słowo jest odrzucane)
    pub max_dtw_distance: f32,
    
    /// Czy stosować log-probability (zalecane dla stabilności numerycznej)
    pub use_log_probability: bool,
}

impl Default for ScoringConfig {
    fn default() -> Self {
        Self {
            weights: ScoringWeights::default(),
            softmax_temperature: 1.0,
            max_dtw_distance: 1000.0,
            use_log_probability: true,
        }
    }
}

/// Oblicza wynik dopasowania kształtu na podstawie odległości DTW.
///
/// Konwertuje odległość (im mniejsza, tym lepsza) na score (im większy, tym lepszy).
///
/// # Wzór
///
/// $$\text{shape\_score} = e^{-\frac{\text{dtw\_distance}}{\sigma}}$$
///
/// Gdzie $\sigma$ kontroluje jak szybko score maleje z odległością.
///
/// # Argumenty
///
/// * `dtw_distance` — odległość DTW (0 = idealne dopasowanie)
/// * `sigma` — parametr skalujący (typowo 100-500)
///
/// # Zwraca
///
/// Score w zakresie (0, 1], gdzie 1 = idealne dopasowanie.
#[inline]
pub fn calculate_shape_score(dtw_distance: f32, sigma: f32) -> f32 {
    if dtw_distance < 0.0 {
        return 1.0;
    }
    (-dtw_distance / sigma).exp()
}

/// Oblicza wynik dopasowania długości słowa.
///
/// Preferuje słowa których długość (w literach) jest zbliżona do
/// długości trajektorii gestu (w pikselach, podzielona przez średnią szerokość klawisza).
///
/// # Wzór
///
/// Używamy funkcji Gaussa:
/// $$\text{length\_score} = e^{-\frac{(L_{word} - L_{gesture})^2}{2\sigma^2}}$$
///
/// # Argumenty
///
/// * `word_length` — długość słowa (liczba liter)
/// * `expected_length` — oczekiwana długość (z trajektorii gestu)
/// * `tolerance` — tolerancja (σ w Gaussie, typowo 1-3)
///
/// # Zwraca
///
/// Score w zakresie (0, 1], gdzie 1 = dokładne dopasowanie długości.
#[inline]
pub fn calculate_length_score(word_length: usize, expected_length: f32, tolerance: f32) -> f32 {
    let diff = word_length as f32 - expected_length;
    let variance = 2.0 * tolerance * tolerance;
    (-(diff * diff) / variance).exp()
}

/// Oblicza wynik częstotliwości słowa.
///
/// Konwertuje surową częstotliwość na log-probability.
///
/// # Wzór
///
/// $$\text{freq\_score} = \log(1 + \text{frequency})$$
///
/// Używamy log(1+f) zamiast log(f) aby uniknąć log(0).
/// Normalizujemy przez maksymalną obserwowaną częstotliwość.
///
/// # Argumenty
///
/// * `frequency` — częstotliwość słowa (np. z korpusu)
/// * `max_frequency` — maksymalna częstotliwość w słowniku (dla normalizacji)
///
/// # Zwraca
///
/// Score w zakresie [0, 1].
#[inline]
pub fn calculate_frequency_score(frequency: u32, max_frequency: u32) -> f32 {
    if max_frequency == 0 {
        return 0.0;
    }
    
    let log_freq = (1.0 + frequency as f32).ln();
    let log_max = (1.0 + max_frequency as f32).ln();
    
    log_freq / log_max
}

/// Oblicza końcowy wynik dopasowania łączący wszystkie składowe.
///
/// # Wzór
///
/// $$\text{final\_score} = w_s \cdot s_{shape} + w_l \cdot s_{length} + w_f \cdot s_{freq}$$
///
/// Gdzie $w_s + w_l + w_f = 1$.
///
/// # Argumenty
///
/// * `shape_score` — wynik dopasowania kształtu (0-1)
/// * `length_score` — wynik dopasowania długości (0-1)
/// * `frequency_score` — wynik częstotliwości (0-1)
/// * `weights` — wagi dla każdej składowej
///
/// # Zwraca
///
/// Wynik końcowy w zakresie [0, 1].
#[inline]
pub fn calculate_final_score(
    shape_score: f32,
    length_score: f32,
    frequency_score: f32,
    weights: &ScoringWeights,
) -> f32 {
    weights.shape * shape_score
        + weights.length * length_score
        + weights.frequency * frequency_score
}

/// Pełna funkcja scoringu dla kandydata.
///
/// Oblicza wszystkie składowe i końcowy wynik.
///
/// # Argumenty
///
/// * `word` — słowo kandydat
/// * `dtw_distance` — odległość DTW gestu do wzorca słowa
/// * `gesture_length_estimate` — szacowana długość słowa z gestu
/// * `word_frequency` — częstotliwość słowa w korpusie
/// * `max_frequency` — maksymalna częstotliwość w słowniku
/// * `config` — konfiguracja scoringu
pub fn calculate_score(
    word: &str,
    dtw_distance: f32,
    gesture_length_estimate: f32,
    word_frequency: u32,
    max_frequency: u32,
    config: &ScoringConfig,
) -> WordScore {
    // Oblicz składowe
    let shape_score = calculate_shape_score(dtw_distance, 200.0);
    let length_score = calculate_length_score(word.len(), gesture_length_estimate, 2.0);
    let frequency_score = calculate_frequency_score(word_frequency, max_frequency);
    
    // Oblicz końcowy wynik
    let final_score = calculate_final_score(
        shape_score,
        length_score,
        frequency_score,
        &config.weights,
    );
    
    WordScore {
        word: word.to_string(),
        final_score,
        shape_score,
        length_score,
        frequency_score,
        probability: 0.0, // Będzie ustawione po softmax
    }
}

/// Normalizuje wyniki przez softmax do prawdopodobieństw.
///
/// # Wzór Softmax
///
/// $$P(w_i) = \frac{e^{s_i / T}}{\sum_{j} e^{s_j / T}}$$
///
/// Gdzie T = temperatura:
/// - T < 1: wyostrza różnice (zwycięzca bierze wszystko)
/// - T = 1: standardowy softmax
/// - T > 1: wyrównuje rozkład
///
/// # Trick numeryczny
///
/// Aby uniknąć overflow przy exp(), odejmujemy max:
/// $$e^{s_i - \max(s)} / \sum_j e^{s_j - \max(s)}$$
pub fn apply_softmax(scores: &mut [WordScore], temperature: f32) {
    if scores.is_empty() {
        return;
    }
    
    let temp = temperature.max(0.01); // Unikaj dzielenia przez 0
    
    // Znajdź max dla stabilności numerycznej
    let max_score = scores.iter()
        .map(|s| s.final_score)
        .fold(f32::NEG_INFINITY, f32::max);
    
    // Oblicz exp((score - max) / temp) dla każdego
    let exp_scores: Vec<f32> = scores.iter()
        .map(|s| ((s.final_score - max_score) / temp).exp())
        .collect();
    
    // Suma exp scores
    let sum_exp: f32 = exp_scores.iter().sum();
    let len = scores.len();
    
    // Normalizuj
    for (score, &exp_score) in scores.iter_mut().zip(exp_scores.iter()) {
        score.probability = if sum_exp > 0.0 {
            exp_score / sum_exp
        } else {
            1.0 / len as f32
        };
    }
}

/// Sortuje wyniki malejąco po prawdopodobieństwie i zwraca top N.
pub fn get_top_candidates(mut scores: Vec<WordScore>, limit: usize) -> Vec<WordScore> {
    // Sortuj malejąco po final_score
    scores.sort_by(|a, b| {
        b.final_score.partial_cmp(&a.final_score).unwrap_or(std::cmp::Ordering::Equal)
    });
    
    scores.truncate(limit);
    scores
}

/// Kompletny pipeline scoringu dla listy kandydatów.
///
/// # Przykład
///
/// ```rust
/// let candidates = vec![
///     ("programming", 50.0, 1000),
///     ("program", 30.0, 5000),
///     ("progress", 80.0, 2000),
/// ];
///
/// let results = score_candidates(&candidates, 8.5, 10000, &ScoringConfig::default());
/// ```
pub fn score_candidates(
    candidates: &[(&str, f32, u32)], // (word, dtw_distance, frequency)
    gesture_length_estimate: f32,
    max_frequency: u32,
    config: &ScoringConfig,
) -> Vec<WordScore> {
    let mut scores: Vec<WordScore> = candidates.iter()
        .filter(|(_, dtw, _)| *dtw <= config.max_dtw_distance)
        .map(|(word, dtw_distance, frequency)| {
            calculate_score(
                word,
                *dtw_distance,
                gesture_length_estimate,
                *frequency,
                max_frequency,
                config,
            )
        })
        .collect();
    
    // Zastosuj softmax
    apply_softmax(&mut scores, config.softmax_temperature);
    
    // Sortuj i zwróć
    get_top_candidates(scores, 10)
}

// ============================================================================
// TESTY
// ============================================================================
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_shape_score() {
        // Idealne dopasowanie
        let score = calculate_shape_score(0.0, 200.0);
        assert!((score - 1.0).abs() < 0.001);
        
        // Dalsze dopasowanie
        let score = calculate_shape_score(200.0, 200.0);
        assert!((score - 0.368).abs() < 0.01); // e^-1 ≈ 0.368
        
        // Bardzo złe dopasowanie
        let score = calculate_shape_score(1000.0, 200.0);
        assert!(score < 0.01);
    }

    #[test]
    fn test_length_score() {
        // Dokładne dopasowanie
        let score = calculate_length_score(5, 5.0, 2.0);
        assert!((score - 1.0).abs() < 0.001);
        
        // Różnica 2 liter przy tolerancji 2
        let score = calculate_length_score(7, 5.0, 2.0);
        assert!(score > 0.5 && score < 1.0);
        
        // Duża różnica
        let score = calculate_length_score(10, 5.0, 2.0);
        assert!(score < 0.1);
    }

    #[test]
    fn test_frequency_score() {
        // Najczęstsze słowo
        let score = calculate_frequency_score(10000, 10000);
        assert!((score - 1.0).abs() < 0.001);
        
        // Rzadkie słowo
        let score = calculate_frequency_score(10, 10000);
        assert!(score < 0.4);
        
        // Zero - log(1+0) = log(1) = 0, wynik = 0
        let score = calculate_frequency_score(0, 10000);
        assert!(score >= 0.0 && score < 0.01);
    }

    #[test]
    fn test_final_score() {
        let weights = ScoringWeights::default(); // 0.5, 0.2, 0.3
        
        // Wszystkie składowe = 1
        let score = calculate_final_score(1.0, 1.0, 1.0, &weights);
        assert!((score - 1.0).abs() < 0.001);
        
        // Wszystkie składowe = 0
        let score = calculate_final_score(0.0, 0.0, 0.0, &weights);
        assert!(score.abs() < 0.001);
        
        // Tylko shape = 1
        let score = calculate_final_score(1.0, 0.0, 0.0, &weights);
        assert!((score - 0.5).abs() < 0.001);
    }

    #[test]
    fn test_softmax() {
        let mut scores = vec![
            WordScore { word: "a".into(), final_score: 0.8, ..WordScore::new("") },
            WordScore { word: "b".into(), final_score: 0.6, ..WordScore::new("") },
            WordScore { word: "c".into(), final_score: 0.4, ..WordScore::new("") },
        ];
        
        apply_softmax(&mut scores, 1.0);
        
        // Prawdopodobieństwa powinny sumować się do 1
        let sum: f32 = scores.iter().map(|s| s.probability).sum();
        assert!((sum - 1.0).abs() < 0.001);
        
        // Wyższy score = wyższe prawdopodobieństwo
        assert!(scores[0].probability > scores[1].probability);
        assert!(scores[1].probability > scores[2].probability);
    }

    #[test]
    fn test_softmax_temperature() {
        let create_scores = || vec![
            WordScore { word: "a".into(), final_score: 0.9, ..WordScore::new("") },
            WordScore { word: "b".into(), final_score: 0.1, ..WordScore::new("") },
        ];
        
        // Niska temperatura = wyostrza różnice
        let mut low_temp = create_scores();
        apply_softmax(&mut low_temp, 0.1);
        
        // Wysoka temperatura = wyrównuje
        let mut high_temp = create_scores();
        apply_softmax(&mut high_temp, 10.0);
        
        // Przy niskiej temp, różnica powinna być większa
        let diff_low = low_temp[0].probability - low_temp[1].probability;
        let diff_high = high_temp[0].probability - high_temp[1].probability;
        
        assert!(diff_low > diff_high);
    }

    #[test]
    fn test_score_candidates() {
        let candidates = vec![
            ("programming", 50.0, 1000_u32),
            ("program", 30.0, 5000),
            ("progress", 80.0, 2000),
        ];
        
        let results = score_candidates(&candidates, 7.0, 10000, &ScoringConfig::default());
        
        assert_eq!(results.len(), 3);
        
        // Wszystkie słowa są w wynikach
        let words: Vec<&str> = results.iter().map(|r| r.word.as_str()).collect();
        assert!(words.contains(&"program"));
        assert!(words.contains(&"programming"));
        assert!(words.contains(&"progress"));
        
        // Prawdopodobieństwa sumują się do 1
        let sum: f32 = results.iter().map(|s| s.probability).sum();
        assert!((sum - 1.0).abs() < 0.001);
        
        // Wszystkie mają niezerowe prawdopodobieństwo
        assert!(results.iter().all(|s| s.probability > 0.0));
    }

    #[test]
    fn test_weights_normalization() {
        let weights = ScoringWeights::new(2.0, 1.0, 1.0);
        let sum = weights.shape + weights.length + weights.frequency;
        assert!((sum - 1.0).abs() < 0.001);
        assert!((weights.shape - 0.5).abs() < 0.001);
    }
}
