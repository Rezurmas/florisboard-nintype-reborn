// ============================================================================
// resample.rs - Resampling ścieżek gestów do równych odstępów
// ============================================================================
//
// Ten moduł implementuje algorytm resamplingu ścieżek gestów, który
// przekształca nieregularnie rozmieszczone punkty na punkty w równych
// odstępach odległościowych.
//
// DLACZEGO TO WAŻNE?
// - Algorytmy rozpoznawania gestów (np. $1 Recognizer) wymagają
//   wektorów o stałej długości
// - Porównywanie gestów wymaga normalizacji
// - Eliminuje wpływ prędkości rysowania na rozpoznawanie
//
// ============================================================================

/// ============================================================================
/// # Interpolacja Liniowa — Wyjaśnienie Matematyczne
/// ============================================================================
///
/// ## Problem
///
/// Mamy dwa punkty `P0 = (x0, y0)` i `P1 = (x1, y1)` oraz chcemy znaleźć
/// punkt `P` leżący na odcinku między nimi w określonej odległości.
///
/// ## Metoda
///
/// Interpolacja liniowa (lerp) oblicza punkt pośredni jako ważoną średnią:
///
/// $$P(t) = P_0 \cdot (1 - t) + P_1 \cdot t$$
///
/// Gdzie `t ∈ [0, 1]`:
/// - `t = 0` → jesteśmy w punkcie `P0`
/// - `t = 1` → jesteśmy w punkcie `P1`
/// - `t = 0.5` → jesteśmy w połowie drogi
///
/// Rozpisane na współrzędne:
///
/// $$x(t) = x_0 + t \cdot (x_1 - x_0)$$
/// $$y(t) = y_0 + t \cdot (y_1 - y_0)$$
///
/// ## Obliczanie `t` z odległości
///
/// Aby znaleźć punkt w określonej odległości `d` od `P0`:
///
/// 1. Oblicz długość odcinka: $L = \sqrt{(x_1-x_0)^2 + (y_1-y_0)^2}$
/// 2. Oblicz parametr: $t = d / L$
/// 3. Podstaw do wzoru interpolacji
///
/// ## Wizualizacja
///
/// ```text
/// Surowe punkty (nieregularne):
/// P0 ●━━━●━●━━━━━━━●━━●━━━━━●━●━━●━━━━━━● Pn
///    ↑   ↑ ↑       ↑  ↑     ↑ ↑  ↑      ↑
///    gęsto        rzadko    gęsto
///
/// Po resamplingu (równe odstępy):
/// ●━━━━━●━━━━━●━━━━━●━━━━━●━━━━━●━━━━━●━━━━━●
/// └──d──┘     └──d──┘     └──d──┘     
///       równa odległość między punktami
/// ```
///
/// ## Algorytm Resamplingu
///
/// ```text
/// 1. Oblicz całkowitą długość ścieżki: L_total = Σ|P[i+1] - P[i]|
/// 2. Oblicz odstęp między punktami: d = L_total / (n - 1)
/// 3. Przejdź wzdłuż ścieżki, wstawiając punkt co odległość d
///    - Gdy dotrzesz do końca segmentu, przejdź do następnego
///    - Użyj interpolacji liniowej dla punktów wewnątrz segmentu
/// ```
///
// ============================================================================

use crate::types::TouchPoint;

/// Punkt 2D dla resamplingu (bez metadanych TouchPoint).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point2D {
    pub x: f32,
    pub y: f32,
}

impl Point2D {
    #[inline]
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
    
    /// Oblicza odległość euklidesową do innego punktu.
    ///
    /// $$d = \sqrt{(x_1 - x_0)^2 + (y_1 - y_0)^2}$$
    #[inline]
    pub fn distance_to(&self, other: &Point2D) -> f32 {
        let dx = other.x - self.x;
        let dy = other.y - self.y;
        (dx * dx + dy * dy).sqrt()
    }
    
    /// Interpolacja liniowa między dwoma punktami.
    ///
    /// $$P(t) = P_0 \cdot (1 - t) + P_1 \cdot t$$
    ///
    /// # Argumenty
    ///
    /// * `other` — punkt docelowy P1
    /// * `t` — parametr interpolacji ∈ [0, 1]
    ///
    /// # Przykład
    ///
    /// ```rust
    /// let p0 = Point2D::new(0.0, 0.0);
    /// let p1 = Point2D::new(10.0, 0.0);
    /// let mid = p0.lerp(&p1, 0.5);
    /// assert_eq!(mid.x, 5.0);
    /// ```
    #[inline]
    pub fn lerp(&self, other: &Point2D, t: f32) -> Point2D {
        // x(t) = x0 + t * (x1 - x0)
        // y(t) = y0 + t * (y1 - y0)
        Point2D {
            x: self.x + t * (other.x - self.x),
            y: self.y + t * (other.y - self.y),
        }
    }
}

impl From<TouchPoint> for Point2D {
    fn from(tp: TouchPoint) -> Self {
        Point2D::new(tp.x, tp.y)
    }
}

impl From<(f32, f32)> for Point2D {
    fn from((x, y): (f32, f32)) -> Self {
        Point2D::new(x, y)
    }
}

/// Oblicza całkowitą długość ścieżki.
///
/// $$L_{total} = \sum_{i=0}^{n-2} |P_{i+1} - P_i|$$
///
/// # Argumenty
///
/// * `points` — wektor punktów ścieżki
///
/// # Zwraca
///
/// Suma odległości między kolejnymi punktami.
#[inline]
pub fn path_length(points: &[Point2D]) -> f32 {
    if points.len() < 2 {
        return 0.0;
    }
    
    points.windows(2)
        .map(|w| w[0].distance_to(&w[1]))
        .sum()
}

/// Dokonuje resamplingu ścieżki do `n` punktów w równych odstępach.
///
/// # Algorytm
///
/// 1. Oblicz całkowitą długość ścieżki: $L = \sum|P_{i+1} - P_i|$
/// 2. Oblicz odstęp między punktami wynikowymi: $d = L / (n - 1)$
/// 3. Przejdź wzdłuż ścieżki, generując punkt co odległość $d$
///
/// # Interpolacja
///
/// Gdy punkt wynikowy wypada wewnątrz segmentu $[P_i, P_{i+1}]$:
///
/// $$t = \frac{d_{remaining}}{|P_{i+1} - P_i|}$$
/// $$P_{new} = P_i \cdot (1 - t) + P_{i+1} \cdot t$$
///
/// # Argumenty
///
/// * `points` — surowy wektor punktów (minimum 2)
/// * `n` — liczba punktów wynikowych
///
/// # Zwraca
///
/// Wektor `n` punktów w równych odstępach wzdłuż ścieżki.
///
/// # Panics
///
/// * Jeśli `points.len() < 2`
/// * Jeśli `n < 2`
///
/// # Przykład
///
/// ```rust
/// let raw = vec![
///     Point2D::new(0.0, 0.0),
///     Point2D::new(10.0, 0.0),  // odległość 10
///     Point2D::new(30.0, 0.0),  // odległość 20, łącznie 30
/// ];
///
/// let resampled = resample(&raw, 4);
/// // Wynik: punkty co 10 jednostek: (0,0), (10,0), (20,0), (30,0)
/// ```
pub fn resample(points: &[Point2D], n: usize) -> Vec<Point2D> {
    assert!(points.len() >= 2, "Need at least 2 points for resampling");
    assert!(n >= 2, "Need at least 2 output points");
    
    // Krok 1: Oblicz całkowitą długość ścieżki
    let total_length = path_length(points);
    
    // Obsłuż przypadek zerowej długości (wszystkie punkty w tym samym miejscu)
    if total_length < f32::EPSILON {
        return vec![points[0]; n];
    }
    
    // Krok 2: Oblicz równy odstęp między punktami wynikowymi
    // d = L / (n - 1)
    let interval = total_length / (n - 1) as f32;
    
    // Krok 3: Generuj punkty wynikowe
    let mut result = Vec::with_capacity(n);
    
    // Pierwszy punkt zawsze taki sam
    result.push(points[0]);
    
    // Zmienne stanu podczas przechodzenia ścieżki
    let mut accumulated_distance = 0.0_f32;  // Dystans od ostatniego wstawionego punktu
    let mut current_segment_idx = 0_usize;   // Indeks aktualnego segmentu [i, i+1]
    let mut current_position = points[0];    // Aktualna pozycja na ścieżce
    
    // Przejdź przez ścieżkę, wstawiając punkty co interval
    while result.len() < n - 1 && current_segment_idx < points.len() - 1 {
        let segment_start = current_position;
        let segment_end = points[current_segment_idx + 1];
        let segment_length = segment_start.distance_to(&segment_end);
        
        // Ile potrzebujemy do następnego punktu wynikowego?
        let distance_needed = interval - accumulated_distance;
        
        if accumulated_distance + segment_length >= interval {
            // Mamy dość dystansu w tym segmencie — wstaw punkt interpolowany
            //
            // t = distance_needed / segment_length
            // P_new = lerp(start, end, t)
            
            let t = distance_needed / segment_length;
            let new_point = segment_start.lerp(&segment_end, t);
            
            result.push(new_point);
            
            // Aktualizuj pozycję — jesteśmy teraz w nowym punkcie
            current_position = new_point;
            accumulated_distance = 0.0;
            
            // Nie przechodzimy do następnego segmentu — może być więcej punktów
            // w tym samym segmencie
        } else {
            // Cały segment nie wystarczy — idź do następnego
            accumulated_distance += segment_length;
            current_segment_idx += 1;
            current_position = segment_end;
        }
    }
    
    // Ostatni punkt zawsze taki sam jak końcowy
    // (może być drobna różnica numeryczna, więc wymuszamy)
    if result.len() < n {
        result.push(*points.last().unwrap());
    }
    
    result
}

/// Resample z automatycznym obliczeniem liczby punktów.
///
/// Oblicza `n` tak aby odstęp był bliski `target_interval`.
///
/// # Argumenty
///
/// * `points` — surowy wektor punktów
/// * `target_interval` — docelowy odstęp między punktami (piksele)
///
/// # Zwraca
///
/// Wektor punktów w przybliżeniu równych odstępach.
pub fn resample_by_interval(points: &[Point2D], target_interval: f32) -> Vec<Point2D> {
    if points.len() < 2 {
        return points.to_vec();
    }
    
    let total_length = path_length(points);
    let n = ((total_length / target_interval).round() as usize).max(2);
    
    resample(points, n)
}

/// Resample wektora TouchPoint (wrapper dla wygody).
pub fn resample_touch_points(points: &[TouchPoint], n: usize) -> Vec<Point2D> {
    let points_2d: Vec<Point2D> = points.iter().map(|&tp| tp.into()).collect();
    resample(&points_2d, n)
}

/// Normalizuje ścieżkę do standardowego rozmiaru bounding box.
///
/// Przydatne dla algorytmów niezależnych od skali gestu.
///
/// # Argumenty
///
/// * `points` — wektor punktów
/// * `target_size` — docelowy rozmiar (wysokość lub szerokość, w zależności co większe)
pub fn normalize_scale(points: &[Point2D], target_size: f32) -> Vec<Point2D> {
    if points.is_empty() {
        return vec![];
    }
    
    // Znajdź bounding box
    let mut min_x = f32::MAX;
    let mut max_x = f32::MIN;
    let mut min_y = f32::MAX;
    let mut max_y = f32::MIN;
    
    for p in points {
        min_x = min_x.min(p.x);
        max_x = max_x.max(p.x);
        min_y = min_y.min(p.y);
        max_y = max_y.max(p.y);
    }
    
    let width = max_x - min_x;
    let height = max_y - min_y;
    let scale = target_size / width.max(height).max(1.0);
    
    // Centruj i skaluj
    let center_x = (min_x + max_x) / 2.0;
    let center_y = (min_y + max_y) / 2.0;
    
    points.iter()
        .map(|p| Point2D::new(
            (p.x - center_x) * scale,
            (p.y - center_y) * scale,
        ))
        .collect()
}

/// Oblicza centroid (środek ciężkości) ścieżki.
///
/// $$C = \frac{1}{n} \sum_{i=0}^{n-1} P_i$$
pub fn centroid(points: &[Point2D]) -> Point2D {
    if points.is_empty() {
        return Point2D::new(0.0, 0.0);
    }
    
    let sum_x: f32 = points.iter().map(|p| p.x).sum();
    let sum_y: f32 = points.iter().map(|p| p.y).sum();
    let n = points.len() as f32;
    
    Point2D::new(sum_x / n, sum_y / n)
}

/// Transluje ścieżkę tak aby centroid był w (0, 0).
pub fn translate_to_origin(points: &[Point2D]) -> Vec<Point2D> {
    let c = centroid(points);
    points.iter()
        .map(|p| Point2D::new(p.x - c.x, p.y - c.y))
        .collect()
}

// ============================================================================
// TESTY
// ============================================================================
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_point2d_distance() {
        let p0 = Point2D::new(0.0, 0.0);
        let p1 = Point2D::new(3.0, 4.0);
        
        assert!((p0.distance_to(&p1) - 5.0).abs() < 0.001);
    }

    #[test]
    fn test_point2d_lerp() {
        let p0 = Point2D::new(0.0, 0.0);
        let p1 = Point2D::new(10.0, 20.0);
        
        let mid = p0.lerp(&p1, 0.5);
        assert!((mid.x - 5.0).abs() < 0.001);
        assert!((mid.y - 10.0).abs() < 0.001);
        
        let quarter = p0.lerp(&p1, 0.25);
        assert!((quarter.x - 2.5).abs() < 0.001);
    }

    #[test]
    fn test_path_length() {
        let points = vec![
            Point2D::new(0.0, 0.0),
            Point2D::new(10.0, 0.0),  // +10
            Point2D::new(10.0, 10.0), // +10
        ];
        
        let length = path_length(&points);
        assert!((length - 20.0).abs() < 0.001);
    }

    #[test]
    fn test_resample_straight_line() {
        // Linia prosta 100 jednostek
        let points = vec![
            Point2D::new(0.0, 0.0),
            Point2D::new(100.0, 0.0),
        ];
        
        let resampled = resample(&points, 5);
        
        assert_eq!(resampled.len(), 5);
        assert!((resampled[0].x - 0.0).abs() < 0.01);
        assert!((resampled[1].x - 25.0).abs() < 0.01);
        assert!((resampled[2].x - 50.0).abs() < 0.01);
        assert!((resampled[3].x - 75.0).abs() < 0.01);
        assert!((resampled[4].x - 100.0).abs() < 0.01);
    }

    #[test]
    fn test_resample_irregular_spacing() {
        // Punkty o nieregularnych odstępach
        let points = vec![
            Point2D::new(0.0, 0.0),
            Point2D::new(5.0, 0.0),   // +5
            Point2D::new(10.0, 0.0),  // +5
            Point2D::new(40.0, 0.0),  // +30 (duży skok)
        ];
        // Całkowita długość: 40
        
        let resampled = resample(&points, 5);
        
        // Oczekiwane: punkty co 10 jednostek
        assert_eq!(resampled.len(), 5);
        assert!((resampled[0].x - 0.0).abs() < 0.01);
        assert!((resampled[4].x - 40.0).abs() < 0.01);
        
        // Punkty powinny być równo rozmieszczone
        for i in 1..5 {
            let dist = resampled[i-1].distance_to(&resampled[i]);
            assert!((dist - 10.0).abs() < 0.1, "Distance {} is not ~10", dist);
        }
    }

    #[test]
    fn test_resample_preserves_endpoints() {
        let points = vec![
            Point2D::new(10.0, 20.0),
            Point2D::new(50.0, 60.0),
            Point2D::new(100.0, 200.0),
        ];
        
        let resampled = resample(&points, 10);
        
        assert_eq!(resampled.first().unwrap().x, 10.0);
        assert_eq!(resampled.first().unwrap().y, 20.0);
        assert!((resampled.last().unwrap().x - 100.0).abs() < 0.01);
        assert!((resampled.last().unwrap().y - 200.0).abs() < 0.01);
    }

    #[test]
    fn test_resample_by_interval() {
        let points = vec![
            Point2D::new(0.0, 0.0),
            Point2D::new(100.0, 0.0),
        ];
        
        // Chcemy punkty co ~20 jednostek
        // 100 / 20 = 5.0, po zaokrągleniu 5 punktów
        let resampled = resample_by_interval(&points, 20.0);
        
        // Oczekujemy 5 punktów z odstępem 25
        assert_eq!(resampled.len(), 5);
    }

    #[test]
    fn test_centroid() {
        let points = vec![
            Point2D::new(0.0, 0.0),
            Point2D::new(10.0, 0.0),
            Point2D::new(10.0, 10.0),
            Point2D::new(0.0, 10.0),
        ];
        
        let c = centroid(&points);
        assert!((c.x - 5.0).abs() < 0.001);
        assert!((c.y - 5.0).abs() < 0.001);
    }

    #[test]
    fn test_normalize_scale() {
        let points = vec![
            Point2D::new(100.0, 100.0),
            Point2D::new(200.0, 100.0),
            Point2D::new(200.0, 200.0),
        ];
        
        let normalized = normalize_scale(&points, 100.0);
        
        // Bounding box powinien być 100x100
        let min_x = normalized.iter().map(|p| p.x).fold(f32::MAX, f32::min);
        let max_x = normalized.iter().map(|p| p.x).fold(f32::MIN, f32::max);
        let width = max_x - min_x;
        
        assert!((width - 100.0).abs() < 0.1);
    }

    #[test]
    fn test_translate_to_origin() {
        let points = vec![
            Point2D::new(100.0, 100.0),
            Point2D::new(200.0, 200.0),
        ];
        
        let translated = translate_to_origin(&points);
        let c = centroid(&translated);
        
        assert!(c.x.abs() < 0.001);
        assert!(c.y.abs() < 0.001);
    }
}
