// ============================================================================
// kalman.rs - Zoptymalizowany Filtr Kalmana 2D dla śledzenia palca
// ============================================================================
//
// Implementacja oparta na dokumentacji: KALMAN_FILTER.md
// Używa czystych obliczeń f32 dla maksymalnej wydajności (bez alokacji).
//
// ============================================================================

use std::f32;

/// Wektor stanu 4D: [x, y, vx, vy]
///
/// Ref: KALMAN_FILTER.md, sekcja "Wektor Stanu"
/// $$\mathbf{x}_k = [x, y, \dot{x}, \dot{y}]^T$$
#[derive(Debug, Clone, Copy, Default)]
#[repr(C, align(16))]  // Alignment dla potencjalnego SIMD
pub struct StateVector {
    /// Pozycja X (piksele)
    pub x: f32,
    /// Pozycja Y (piksele)
    pub y: f32,
    /// Prędkość X (piksele/sekundę)
    pub vx: f32,
    /// Prędkość Y (piksele/sekundę)
    pub vy: f32,
}

impl StateVector {
    #[inline]
    pub const fn new(x: f32, y: f32, vx: f32, vy: f32) -> Self {
        Self { x, y, vx, vy }
    }
    
    #[inline]
    pub const fn from_position(x: f32, y: f32) -> Self {
        Self { x, y, vx: 0.0, vy: 0.0 }
    }
    
    /// Zwraca pozycję jako tuple.
    #[inline]
    pub const fn position(&self) -> (f32, f32) {
        (self.x, self.y)
    }
    
    /// Zwraca prędkość jako tuple.
    #[inline]
    pub const fn velocity(&self) -> (f32, f32) {
        (self.vx, self.vy)
    }
    
    /// Oblicza prędkość (magnitude).
    #[inline]
    pub fn speed(&self) -> f32 {
        (self.vx * self.vx + self.vy * self.vy).sqrt()
    }
}

/// Macierz kowariancji 4x4 (symetryczna).
///
/// Ref: KALMAN_FILTER.md, sekcja "Macierz Kowariancji Błędu (P)"
///
/// $$\mathbf{P} = \begin{bmatrix}
/// \sigma_x^2 & \sigma_{xy} & \sigma_{x\dot{x}} & \sigma_{x\dot{y}} \\
/// \sigma_{xy} & \sigma_y^2 & \sigma_{y\dot{x}} & \sigma_{y\dot{y}} \\
/// \sigma_{x\dot{x}} & \sigma_{y\dot{x}} & \sigma_{\dot{x}}^2 & \sigma_{\dot{x}\dot{y}} \\
/// \sigma_{x\dot{y}} & \sigma_{y\dot{y}} & \sigma_{\dot{x}\dot{y}} & \sigma_{\dot{y}}^2
/// \end{bmatrix}$$
///
/// Przechowujemy jako płaską tablicę row-major dla cache-friendliness.
#[derive(Debug, Clone, Copy)]
#[repr(C, align(64))]  // Cała macierz w jednej cache line
pub struct CovarianceMatrix {
    /// Elementy macierzy 4x4 w kolejności row-major
    pub data: [f32; 16],
}

impl Default for CovarianceMatrix {
    fn default() -> Self {
        Self::identity()
    }
}

impl CovarianceMatrix {
    /// Macierz jednostkowa.
    #[inline]
    pub const fn identity() -> Self {
        Self {
            data: [
                1.0, 0.0, 0.0, 0.0,
                0.0, 1.0, 0.0, 0.0,
                0.0, 0.0, 1.0, 0.0,
                0.0, 0.0, 0.0, 1.0,
            ],
        }
    }
    
    /// Macierz diagonalna.
    #[inline]
    pub const fn diagonal(d0: f32, d1: f32, d2: f32, d3: f32) -> Self {
        Self {
            data: [
                d0,  0.0, 0.0, 0.0,
                0.0, d1,  0.0, 0.0,
                0.0, 0.0, d2,  0.0,
                0.0, 0.0, 0.0, d3,
            ],
        }
    }
    
    /// Dostęp do elementu (row, col).
    #[inline]
    pub fn get(&self, row: usize, col: usize) -> f32 {
        debug_assert!(row < 4 && col < 4);
        self.data[row * 4 + col]
    }
    
    /// Ustawia element (row, col).
    #[inline]
    pub fn set(&mut self, row: usize, col: usize, value: f32) {
        debug_assert!(row < 4 && col < 4);
        self.data[row * 4 + col] = value;
    }
    
    /// Mnożenie macierzy: self × other
    ///
    /// Complexity: O(n³) = 64 operacji dla 4x4
    #[inline]
    pub fn multiply(&self, other: &CovarianceMatrix) -> CovarianceMatrix {
        let mut result = CovarianceMatrix { data: [0.0; 16] };
        
        for i in 0..4 {
            for j in 0..4 {
                let mut sum = 0.0;
                for k in 0..4 {
                    sum += self.get(i, k) * other.get(k, j);
                }
                result.set(i, j, sum);
            }
        }
        
        result
    }
    
    /// Transpozycja macierzy.
    #[inline]
    pub fn transpose(&self) -> CovarianceMatrix {
        CovarianceMatrix {
            data: [
                self.data[0], self.data[4], self.data[8],  self.data[12],
                self.data[1], self.data[5], self.data[9],  self.data[13],
                self.data[2], self.data[6], self.data[10], self.data[14],
                self.data[3], self.data[7], self.data[11], self.data[15],
            ],
        }
    }
    
    /// Dodawanie macierzy: self + other
    #[inline]
    pub fn add(&self, other: &CovarianceMatrix) -> CovarianceMatrix {
        let mut result = CovarianceMatrix { data: [0.0; 16] };
        for i in 0..16 {
            result.data[i] = self.data[i] + other.data[i];
        }
        result
    }
    
    /// Odejmowanie macierzy: self - other
    #[inline]
    pub fn sub(&self, other: &CovarianceMatrix) -> CovarianceMatrix {
        let mut result = CovarianceMatrix { data: [0.0; 16] };
        for i in 0..16 {
            result.data[i] = self.data[i] - other.data[i];
        }
        result
    }
}

/// Macierz 2x2 dla obliczeń pomocniczych.
#[derive(Debug, Clone, Copy, Default)]
pub struct Matrix2x2 {
    pub data: [f32; 4],
}

impl Matrix2x2 {
    #[inline]
    pub const fn new(m00: f32, m01: f32, m10: f32, m11: f32) -> Self {
        Self { data: [m00, m01, m10, m11] }
    }
    
    /// Inwersja macierzy 2x2.
    ///
    /// $$\mathbf{A}^{-1} = \frac{1}{\det(\mathbf{A})} \begin{bmatrix} d & -b \\ -c & a \end{bmatrix}$$
    #[inline]
    pub fn inverse(&self) -> Option<Matrix2x2> {
        let a = self.data[0];
        let b = self.data[1];
        let c = self.data[2];
        let d = self.data[3];
        
        let det = a * d - b * c;
        
        // Sprawdź czy macierz jest odwracalna
        if det.abs() < 1e-10 {
            return None;
        }
        
        let inv_det = 1.0 / det;
        
        Some(Matrix2x2::new(
            d * inv_det,
            -b * inv_det,
            -c * inv_det,
            a * inv_det,
        ))
    }
}

/// Zoptymalizowany Filtr Kalmana 2D dla śledzenia palca.
///
/// # Algorytm
///
/// Ref: KALMAN_FILTER.md
///
/// **Faza Predykcji:**
/// - $\hat{\mathbf{x}}_{k|k-1} = \mathbf{A}\hat{\mathbf{x}}_{k-1|k-1}$
/// - $\mathbf{P}_{k|k-1} = \mathbf{A}\mathbf{P}_{k-1|k-1}\mathbf{A}^T + \mathbf{Q}$
///
/// **Faza Korekcji:**
/// - $\mathbf{K}_k = \mathbf{P}_{k|k-1}\mathbf{H}^T(\mathbf{H}\mathbf{P}_{k|k-1}\mathbf{H}^T + \mathbf{R})^{-1}$
/// - $\hat{\mathbf{x}}_{k|k} = \hat{\mathbf{x}}_{k|k-1} + \mathbf{K}_k(\mathbf{z}_k - \mathbf{H}\hat{\mathbf{x}}_{k|k-1})$
/// - $\mathbf{P}_{k|k} = (\mathbf{I} - \mathbf{K}_k\mathbf{H})\mathbf{P}_{k|k-1}$
///
/// # Optymalizacje
///
/// 1. **Brak alokacji** — wszystkie operacje na stosie
/// 2. **Cache-friendly** — macierze wyrównane do cache line
/// 3. **Inline** — wszystkie metody inline dla eliminacji call overhead
/// 4. **Uproszczona H** — macierz pomiaru jest stała, więc niektóre mnożenia są zoptymalizowane
#[derive(Debug, Clone)]
pub struct KalmanFilter2D {
    /// Aktualny estymowany stan: [x, y, vx, vy]
    pub state: StateVector,
    
    /// Macierz kowariancji błędu estymacji (4x4)
    pub covariance: CovarianceMatrix,
    
    /// Macierz kowariancji szumu procesu Q (4x4)
    /// Reprezentuje niepewność modelu ruchu.
    process_noise: CovarianceMatrix,
    
    /// Wariancja szumu pomiaru (σ² sensora)
    /// Zakładamy izotropowy szum: σx = σy
    measurement_noise_variance: f32,
    
    /// Ostatni krok czasowy (sekundy)
    dt: f32,
    
    /// Czy filtr został zainicjalizowany pomiarem
    initialized: bool,
}

/// Konfiguracja filtra Kalmana.
#[derive(Debug, Clone, Copy)]
pub struct KalmanConfig {
    /// Wariancja szumu pomiaru (piksele²)
    /// Typowo: 4-25 dla ekranów dotykowych
    pub measurement_noise: f32,
    
    /// Wariancja przyspieszenia procesu (piksele²/s⁴)
    /// Wyższe = bardziej ufamy pomiarom
    /// Typowo: 10000-1000000 dla gestów palcem
    pub process_noise_acceleration: f32,
    
    /// Początkowa niepewność pozycji (piksele²)
    pub initial_position_variance: f32,
    
    /// Początkowa niepewność prędkości (piksele²/s²)
    pub initial_velocity_variance: f32,
}

impl Default for KalmanConfig {
    fn default() -> Self {
        Self {
            measurement_noise: 9.0,              // σ = 3 piksele
            process_noise_acceleration: 250000.0, // σ_a = 500 px/s²
            initial_position_variance: 100.0,     // σ = 10 pikseli
            initial_velocity_variance: 10000.0,   // σ = 100 px/s
        }
    }
}

impl KalmanFilter2D {
    /// Tworzy nowy filtr Kalmana z domyślną konfiguracją.
    pub fn new() -> Self {
        Self::with_config(KalmanConfig::default())
    }
    
    /// Tworzy filtr z niestandardową konfiguracją.
    pub fn with_config(config: KalmanConfig) -> Self {
        let initial_covariance = CovarianceMatrix::diagonal(
            config.initial_position_variance,
            config.initial_position_variance,
            config.initial_velocity_variance,
            config.initial_velocity_variance,
        );
        
        Self {
            state: StateVector::default(),
            covariance: initial_covariance,
            process_noise: CovarianceMatrix::identity(), // Zostanie obliczony w predict()
            measurement_noise_variance: config.measurement_noise,
            dt: 1.0 / 60.0, // Domyślnie 60 FPS
            initialized: false,
        }
    }
    
    /// Resetuje filtr do stanu początkowego.
    pub fn reset(&mut self) {
        self.state = StateVector::default();
        self.covariance = CovarianceMatrix::diagonal(100.0, 100.0, 10000.0, 10000.0);
        self.initialized = false;
    }
    
    /// Inicjalizuje filtr pierwszym pomiarem.
    ///
    /// Wywołaj przed pierwszym użyciem predict/update.
    #[inline]
    pub fn initialize(&mut self, x: f32, y: f32) {
        self.state = StateVector::from_position(x, y);
        self.initialized = true;
    }
    
    /// Czy filtr został zainicjalizowany?
    #[inline]
    pub fn is_initialized(&self) -> bool {
        self.initialized
    }
    
    /// Faza predykcji — przewiduje stan na podstawie modelu ruchu.
    ///
    /// # Wzory matematyczne
    ///
    /// Ref: KALMAN_FILTER.md, sekcja "Faza 1: Predykcja"
    ///
    /// **Predykcja stanu:**
    /// $$\hat{\mathbf{x}}_{k|k-1} = \mathbf{A}\hat{\mathbf{x}}_{k-1|k-1}$$
    ///
    /// Gdzie macierz przejścia A dla modelu prędkości stałej:
    /// $$\mathbf{A} = \begin{bmatrix}
    /// 1 & 0 & \Delta t & 0 \\
    /// 0 & 1 & 0 & \Delta t \\
    /// 0 & 0 & 1 & 0 \\
    /// 0 & 0 & 0 & 1
    /// \end{bmatrix}$$
    ///
    /// **Predykcja kowariancji:**
    /// $$\mathbf{P}_{k|k-1} = \mathbf{A}\mathbf{P}_{k-1|k-1}\mathbf{A}^T + \mathbf{Q}$$
    ///
    /// # Argumenty
    ///
    /// * `dt` — krok czasowy w sekundach (np. 0.016 dla 60 FPS)
    /// * `process_noise_acceleration` — wariancja przyspieszenia σ_a²
    #[inline]
    pub fn predict(&mut self, dt: f32, process_noise_acceleration: f32) {
        self.dt = dt;
        
        // =====================================================================
        // Krok 1: Predykcja stanu
        // x_new = x + vx * dt
        // y_new = y + vy * dt
        // vx_new = vx (prędkość stała)
        // vy_new = vy
        // =====================================================================
        self.state.x += self.state.vx * dt;
        self.state.y += self.state.vy * dt;
        // vx, vy pozostają bez zmian
        
        // =====================================================================
        // Krok 2: Oblicz macierz szumu procesu Q
        //
        // Ref: KALMAN_FILTER.md, sekcja "Macierz Q"
        //
        // Dla modelu z losowym przyspieszeniem:
        // Q = G * G^T * σ_a²
        //
        // Gdzie G = [dt²/2, dt²/2, dt, dt]^T
        //
        // Q = | dt⁴/4  0      dt³/2  0     |
        //     | 0      dt⁴/4  0      dt³/2 | * σ_a²
        //     | dt³/2  0      dt²    0     |
        //     | 0      dt³/2  0      dt²   |
        // =====================================================================
        let dt2 = dt * dt;
        let dt3 = dt2 * dt;
        let dt4 = dt2 * dt2;
        
        let q = process_noise_acceleration;
        
        self.process_noise = CovarianceMatrix {
            data: [
                dt4 * 0.25 * q, 0.0,            dt3 * 0.5 * q, 0.0,
                0.0,            dt4 * 0.25 * q, 0.0,           dt3 * 0.5 * q,
                dt3 * 0.5 * q,  0.0,            dt2 * q,       0.0,
                0.0,            dt3 * 0.5 * q,  0.0,           dt2 * q,
            ],
        };
        
        // =====================================================================
        // Krok 3: Predykcja kowariancji
        // P = A * P * A^T + Q
        //
        // Zoptymalizowane: zamiast pełnego mnożenia macierzy, wykorzystujemy
        // strukturę macierzy A (większość elementów to 0 lub 1).
        //
        // A * x = [x + vx*dt, y + vy*dt, vx, vy]
        //
        // Dla P po transformacji A*P*A^T:
        // P'[i,j] = P[i,j] + dt*(P[i,j+2] + P[i+2,j]) + dt²*P[i+2,j+2]
        // (dla pozycji)
        // =====================================================================
        let p = &self.covariance;
        
        // Nowa macierz P po predykcji (optymalizacja inline)
        let mut p_new = CovarianceMatrix { data: [0.0; 16] };
        
        // Blok pozycja-pozycja (górny lewy 2x2)
        // P'[0,0] = P[0,0] + 2*dt*P[0,2] + dt²*P[2,2]
        p_new.data[0] = p.data[0] + 2.0*dt*p.data[2] + dt2*p.data[10];
        p_new.data[1] = p.data[1] + dt*(p.data[3] + p.data[9]) + dt2*p.data[11];
        p_new.data[4] = p_new.data[1]; // Symetria
        p_new.data[5] = p.data[5] + 2.0*dt*p.data[7] + dt2*p.data[15];
        
        // Blok pozycja-prędkość (górny prawy 2x2)
        p_new.data[2] = p.data[2] + dt*p.data[10];
        p_new.data[3] = p.data[3] + dt*p.data[11];
        p_new.data[6] = p.data[6] + dt*p.data[14];
        p_new.data[7] = p.data[7] + dt*p.data[15];
        
        // Blok prędkość-pozycja (symetria)
        p_new.data[8] = p_new.data[2];
        p_new.data[9] = p_new.data[6];
        p_new.data[12] = p_new.data[3];
        p_new.data[13] = p_new.data[7];
        
        // Blok prędkość-prędkość (dolny prawy 2x2) - bez zmian przez A
        p_new.data[10] = p.data[10];
        p_new.data[11] = p.data[11];
        p_new.data[14] = p.data[14];
        p_new.data[15] = p.data[15];
        
        // Dodaj szum procesu Q
        for i in 0..16 {
            p_new.data[i] += self.process_noise.data[i];
        }
        
        self.covariance = p_new;
    }
    
    /// Faza korekcji — aktualizuje estymację na podstawie pomiaru.
    ///
    /// # Wzory matematyczne
    ///
    /// Ref: KALMAN_FILTER.md, sekcja "Faza 2: Korekcja"
    ///
    /// **Wzmocnienie Kalmana:**
    /// $$\mathbf{K} = \mathbf{P}\mathbf{H}^T(\mathbf{H}\mathbf{P}\mathbf{H}^T + \mathbf{R})^{-1}$$
    ///
    /// Gdzie H = [[1,0,0,0], [0,1,0,0]] (mierzymy tylko pozycję)
    ///
    /// **Innowacja (residuum):**
    /// $$\mathbf{y} = \mathbf{z} - \mathbf{H}\hat{\mathbf{x}}_{k|k-1}$$
    ///
    /// **Aktualizacja stanu:**
    /// $$\hat{\mathbf{x}}_{k|k} = \hat{\mathbf{x}}_{k|k-1} + \mathbf{K}\mathbf{y}$$
    ///
    /// **Aktualizacja kowariancji:**
    /// $$\mathbf{P}_{k|k} = (\mathbf{I} - \mathbf{K}\mathbf{H})\mathbf{P}_{k|k-1}$$
    ///
    /// # Argumenty
    ///
    /// * `z_x`, `z_y` — zmierzona pozycja (piksele)
    ///
    /// # Zwraca
    ///
    /// Zaktualizowany wektor stanu.
    #[inline]
    pub fn update(&mut self, z_x: f32, z_y: f32) -> StateVector {
        if !self.initialized {
            self.initialize(z_x, z_y);
            return self.state;
        }
        
        let r = self.measurement_noise_variance;
        let p = &self.covariance;
        
        // =====================================================================
        // Krok 1: Oblicz innowację (residuum)
        // y = z - H * x
        // Ponieważ H wybiera tylko pozycję: y = [z_x - x, z_y - y]
        // =====================================================================
        let innovation_x = z_x - self.state.x;
        let innovation_y = z_y - self.state.y;
        
        // =====================================================================
        // Krok 2: Oblicz S = H * P * H^T + R
        //
        // Ponieważ H = [[1,0,0,0], [0,1,0,0]]:
        // H * P * H^T = górny lewy blok 2x2 macierzy P
        // S = [[P[0,0]+R, P[0,1]], [P[1,0], P[1,1]+R]]
        // =====================================================================
        let s = Matrix2x2::new(
            p.data[0] + r,  // S[0,0]
            p.data[1],      // S[0,1]
            p.data[4],      // S[1,0]
            p.data[5] + r,  // S[1,1]
        );
        
        // =====================================================================
        // Krok 3: Oblicz S^(-1)
        // =====================================================================
        let s_inv = match s.inverse() {
            Some(inv) => inv,
            None => {
                // Macierz nieodwracalna - użyj tylko pomiaru
                self.state.x = z_x;
                self.state.y = z_y;
                return self.state;
            }
        };
        
        // =====================================================================
        // Krok 4: Oblicz wzmocnienie Kalmana K = P * H^T * S^(-1)
        //
        // P * H^T = pierwszych 2 kolumn P (ponieważ H^T = [[1,0], [0,1], [0,0], [0,0]])
        // K jest macierzą 4x2
        //
        // K[i,j] = sum_k(P[i,k] * H^T[k,j]) * S^(-1)[j,:]
        // = (P[i,0] * S^(-1)[0,j] + P[i,1] * S^(-1)[1,j])
        //
        // Ale tu liczymy K * y bezpośrednio dla wydajności.
        // =====================================================================
        
        // Kolumny P potrzebne do K
        let ph_t = [
            [p.data[0], p.data[1]],   // P[0,:2]
            [p.data[4], p.data[5]],   // P[1,:2]
            [p.data[8], p.data[9]],   // P[2,:2]
            [p.data[12], p.data[13]], // P[3,:2]
        ];
        
        // K * S^(-1) dla każdego wiersza
        let mut k = [[0.0f32; 2]; 4];
        for i in 0..4 {
            k[i][0] = ph_t[i][0] * s_inv.data[0] + ph_t[i][1] * s_inv.data[2];
            k[i][1] = ph_t[i][0] * s_inv.data[1] + ph_t[i][1] * s_inv.data[3];
        }
        
        // =====================================================================
        // Krok 5: Aktualizuj stan
        // x = x + K * y
        // =====================================================================
        self.state.x += k[0][0] * innovation_x + k[0][1] * innovation_y;
        self.state.y += k[1][0] * innovation_x + k[1][1] * innovation_y;
        self.state.vx += k[2][0] * innovation_x + k[2][1] * innovation_y;
        self.state.vy += k[3][0] * innovation_x + k[3][1] * innovation_y;
        
        // =====================================================================
        // Krok 6: Aktualizuj kowariancję
        // P = (I - K * H) * P
        //
        // K * H = macierz 4x4 gdzie:
        // (K * H)[i,j] = K[i,0] dla j=0, K[i,1] dla j=1, 0 dla j>=2
        // =====================================================================
        
        // I - K * H
        let i_kh = [
            [1.0 - k[0][0], -k[0][1],      0.0, 0.0],
            [-k[1][0],      1.0 - k[1][1], 0.0, 0.0],
            [-k[2][0],      -k[2][1],      1.0, 0.0],
            [-k[3][0],      -k[3][1],      0.0, 1.0],
        ];
        
        // P_new = (I - K * H) * P
        let mut p_new = CovarianceMatrix { data: [0.0; 16] };
        for i in 0..4 {
            for j in 0..4 {
                let mut sum = 0.0;
                for l in 0..4 {
                    sum += i_kh[i][l] * p.data[l * 4 + j];
                }
                p_new.data[i * 4 + j] = sum;
            }
        }
        
        self.covariance = p_new;
        
        self.state
    }
    
    /// Kombinowana operacja predykcja + aktualizacja.
    ///
    /// Wygodna metoda dla typowego użycia.
    #[inline]
    pub fn process(&mut self, z_x: f32, z_y: f32, dt: f32, process_noise: f32) -> StateVector {
        self.predict(dt, process_noise);
        self.update(z_x, z_y)
    }
    
    /// Zwraca estymowaną pozycję.
    #[inline]
    pub fn position(&self) -> (f32, f32) {
        self.state.position()
    }
    
    /// Zwraca estymowaną prędkość.
    #[inline]
    pub fn velocity(&self) -> (f32, f32) {
        self.state.velocity()
    }
    
    /// Przewiduje pozycję w przyszłości (bez aktualizacji stanu).
    ///
    /// Przydatne do kompensacji opóźnienia renderingu.
    #[inline]
    pub fn predict_position(&self, dt_ahead: f32) -> (f32, f32) {
        (
            self.state.x + self.state.vx * dt_ahead,
            self.state.y + self.state.vy * dt_ahead,
        )
    }
}

impl Default for KalmanFilter2D {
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

    #[test]
    fn test_state_vector_speed() {
        let state = StateVector::new(0.0, 0.0, 3.0, 4.0);
        assert!((state.speed() - 5.0).abs() < 0.001);
    }

    #[test]
    fn test_covariance_diagonal() {
        let p = CovarianceMatrix::diagonal(1.0, 2.0, 3.0, 4.0);
        assert_eq!(p.get(0, 0), 1.0);
        assert_eq!(p.get(1, 1), 2.0);
        assert_eq!(p.get(2, 2), 3.0);
        assert_eq!(p.get(3, 3), 4.0);
        assert_eq!(p.get(0, 1), 0.0);
    }

    #[test]
    fn test_matrix2x2_inverse() {
        let m = Matrix2x2::new(4.0, 7.0, 2.0, 6.0);
        let inv = m.inverse().unwrap();
        
        // M * M^(-1) powinno dać I
        // det = 4*6 - 7*2 = 10
        // inv = [0.6, -0.7, -0.2, 0.4]
        assert!((inv.data[0] - 0.6).abs() < 0.001);
        assert!((inv.data[1] - -0.7).abs() < 0.001);
    }

    #[test]
    fn test_kalman_initialization() {
        let mut kf = KalmanFilter2D::new();
        assert!(!kf.is_initialized());
        
        kf.initialize(100.0, 200.0);
        assert!(kf.is_initialized());
        assert_eq!(kf.position(), (100.0, 200.0));
        assert_eq!(kf.velocity(), (0.0, 0.0));
    }

    #[test]
    fn test_kalman_predict() {
        let mut kf = KalmanFilter2D::new();
        kf.initialize(100.0, 200.0);
        kf.state.vx = 10.0; // 10 px/s
        
        kf.predict(0.1, 1000.0); // 100ms, some process noise
        
        // Pozycja powinna przesunąć się o v * dt = 10 * 0.1 = 1 piksel
        assert!((kf.state.x - 101.0).abs() < 0.01);
        assert!((kf.state.y - 200.0).abs() < 0.01);
    }

    #[test]
    fn test_kalman_update() {
        let mut kf = KalmanFilter2D::new();
        kf.initialize(100.0, 200.0);
        
        // Symulacja pomiaru daleko od estymacji
        kf.update(110.0, 210.0);
        
        // Stan powinien przesunąć się w stronę pomiaru
        assert!(kf.state.x > 100.0);
        assert!(kf.state.y > 200.0);
    }

    #[test]
    fn test_kalman_smoothing() {
        let mut kf = KalmanFilter2D::new();
        
        // Symuluj szumione pomiary wzdłuż linii prostej
        let dt = 1.0 / 60.0;
        let process_noise = 100000.0;
        
        for i in 0..60 {
            let true_x = i as f32 * 10.0; // 10 px/frame = 600 px/s
            let noise = ((i * 7) % 5) as f32 - 2.0; // pseudo-random noise
            let measured_x = true_x + noise;
            
            kf.process(measured_x, 0.0, dt, process_noise);
        }
        
        // Prędkość powinna być bliska 600 px/s
        let (vx, _) = kf.velocity();
        assert!(vx > 500.0 && vx < 700.0, "Expected ~600 px/s, got {}", vx);
    }

    #[test]
    fn test_kalman_predict_position() {
        let mut kf = KalmanFilter2D::new();
        kf.initialize(0.0, 0.0);
        kf.state.vx = 100.0; // 100 px/s
        kf.state.vy = 50.0;
        
        let (pred_x, pred_y) = kf.predict_position(0.1);
        
        assert!((pred_x - 10.0).abs() < 0.01);
        assert!((pred_y - 5.0).abs() < 0.01);
    }
}
