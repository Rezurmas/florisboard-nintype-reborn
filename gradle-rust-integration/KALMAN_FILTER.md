# Filtr Kalmana 2D - Dokumentacja Matematyczna

## Wprowadzenie

Filtr Kalmana to algorytm estymacji stanu systemu dynamicznego na podstawie
zaszumionych pomiarów. W kontekście Nintype, używamy go do:

1. **Wygładzania trajektorii palca** (usuwanie szumu sensora)
2. **Przewidywania pozycji** (kompensacja opóźnienia touch samplingу)
3. **Estymacji prędkości** (bez różniczkowania numerycznego)

---

## Model Systemu

### Wektor Stanu

Dla śledzenia palca w 2D definiujemy wektor stanu:

$$
\mathbf{x}_k = \begin{bmatrix} x \\ y \\ \dot{x} \\ \dot{y} \end{bmatrix}
$$

Gdzie:
- $x, y$ — pozycja palca (piksele)
- $\dot{x}, \dot{y}$ — prędkość palca (piksele/sekundę)

### Równanie Stanu (Process Model)

Stan ewoluuje w czasie zgodnie z modelem ruchu jednostajnego:

$$
\mathbf{x}_k = \mathbf{A} \mathbf{x}_{k-1} + \mathbf{B} \mathbf{u}_k + \mathbf{w}_k
$$

Gdzie:
- $\mathbf{A}$ — macierz przejścia stanu (state transition matrix)
- $\mathbf{B}$ — macierz sterowania (control input matrix)
- $\mathbf{u}_k$ — wektor sterowania (np. przyspieszenie)
- $\mathbf{w}_k$ — szum procesu (process noise)

### Macierz Przejścia Stanu

Dla modelu prędkości stałej z krokiem czasowym $\Delta t$:

$$
\mathbf{A} = \begin{bmatrix}
1 & 0 & \Delta t & 0 \\
0 & 1 & 0 & \Delta t \\
0 & 0 & 1 & 0 \\
0 & 0 & 0 & 1
\end{bmatrix}
$$

**Interpretacja**: Nowa pozycja = stara pozycja + prędkość × czas

### Równanie Pomiaru (Measurement Model)

Sensor dotykowy mierzy tylko pozycję (nie prędkość):

$$
\mathbf{z}_k = \mathbf{H} \mathbf{x}_k + \mathbf{v}_k
$$

Gdzie:
- $\mathbf{z}_k$ — wektor pomiaru (odczyt z sensora)
- $\mathbf{H}$ — macierz pomiaru (observation matrix)
- $\mathbf{v}_k$ — szum pomiaru (measurement noise)

$$
\mathbf{H} = \begin{bmatrix}
1 & 0 & 0 & 0 \\
0 & 1 & 0 & 0
\end{bmatrix}
$$

$$
\mathbf{z}_k = \begin{bmatrix} x_{measured} \\ y_{measured} \end{bmatrix}
$$

---

## Macierze Kowariancji

### Co to jest Kowariancja?

**Kowariancja** mierzy jak dwie zmienne losowe zmieniają się razem:

$$
\text{Cov}(X, Y) = E[(X - \mu_X)(Y - \mu_Y)]
$$

- $\text{Cov} > 0$: gdy X rośnie, Y też rośnie
- $\text{Cov} < 0$: gdy X rośnie, Y maleje
- $\text{Cov} = 0$: zmienne niezależne

### Macierz Kowariancji Błędu (P)

Macierz $\mathbf{P}$ reprezentuje **niepewność naszej estymacji stanu**:

$$
\mathbf{P}_k = E[(\mathbf{x}_k - \hat{\mathbf{x}}_k)(\mathbf{x}_k - \hat{\mathbf{x}}_k)^T]
$$

Dla naszego 4-wymiarowego stanu:

$$
\mathbf{P} = \begin{bmatrix}
\sigma_x^2 & \sigma_{xy} & \sigma_{x\dot{x}} & \sigma_{x\dot{y}} \\
\sigma_{xy} & \sigma_y^2 & \sigma_{y\dot{x}} & \sigma_{y\dot{y}} \\
\sigma_{x\dot{x}} & \sigma_{y\dot{x}} & \sigma_{\dot{x}}^2 & \sigma_{\dot{x}\dot{y}} \\
\sigma_{x\dot{y}} & \sigma_{y\dot{y}} & \sigma_{\dot{x}\dot{y}} & \sigma_{\dot{y}}^2
\end{bmatrix}
$$

**Interpretacja elementów**:
- **Diagonala** ($\sigma_x^2$, $\sigma_y^2$, etc.): wariancja (niepewność) każdej zmiennej
- **Poza diagonalą**: korelacje między zmiennymi

### Dlaczego P jest Kluczowe dla Przewidywania Ruchu Palca?

```
Scenariusz: Palec porusza się w prawo
┌────────────────────────────────────────────────────────────────┐
│                                                                │
│  Małe P (wysoka pewność):        Duże P (niska pewność):       │
│  ●━━━━━━━▶                       ●╍╍╍╍╍╍╍▶                     │
│  Estymacja blisko pomiarów       Estymacja "rozmazana"         │
│                                                                │
└────────────────────────────────────────────────────────────────┘
```

Macierz P mówi nam:
1. **Jak bardzo ufać predykcji** vs. **jak bardzo ufać pomiarowi**
2. **Kierunek niepewności** (np. niepewność większa w osi Y niż X)
3. **Korelacje** (np. jeśli pozycja X jest niepewna, to prędkość X też)

---

## Algorytm Filtra Kalmana

### Faza 1: Predykcja (Predict)

**Przewidujemy stan na podstawie modelu ruchu:**

$$
\hat{\mathbf{x}}_{k|k-1} = \mathbf{A} \hat{\mathbf{x}}_{k-1|k-1} + \mathbf{B} \mathbf{u}_k
$$

**Przewidujemy niepewność:**

$$
\mathbf{P}_{k|k-1} = \mathbf{A} \mathbf{P}_{k-1|k-1} \mathbf{A}^T + \mathbf{Q}
$$

Gdzie $\mathbf{Q}$ to **macierz kowariancji szumu procesu** (jak bardzo model może się mylić).

### Faza 2: Korekcja (Update)

**Obliczamy wzmocnienie Kalmana (Kalman Gain):**

$$
\mathbf{K}_k = \mathbf{P}_{k|k-1} \mathbf{H}^T (\mathbf{H} \mathbf{P}_{k|k-1} \mathbf{H}^T + \mathbf{R})^{-1}
$$

Gdzie $\mathbf{R}$ to **macierz kowariancji szumu pomiaru** (jak bardzo sensor się myli).

**Interpretacja K:**
- $K \approx 0$: ufaj predykcji, ignoruj pomiar (szum sensora duży)
- $K \approx 1$: ufaj pomiarowi, ignoruj predykcję (model niepewny)

**Aktualizujemy estymację stanu:**

$$
\hat{\mathbf{x}}_{k|k} = \hat{\mathbf{x}}_{k|k-1} + \mathbf{K}_k (\mathbf{z}_k - \mathbf{H} \hat{\mathbf{x}}_{k|k-1})
$$

Wyrażenie $(\mathbf{z}_k - \mathbf{H} \hat{\mathbf{x}}_{k|k-1})$ to **innowacja** (różnica między pomiarem a predykcją).

**Aktualizujemy macierz kowariancji:**

$$
\mathbf{P}_{k|k} = (\mathbf{I} - \mathbf{K}_k \mathbf{H}) \mathbf{P}_{k|k-1}
$$

Po korekcji, $\mathbf{P}$ **zmniejsza się** — stajemy się bardziej pewni.

---

## Macierz Q — Szum Procesu

Macierz $\mathbf{Q}$ modeluje **niepewność modelu dynamicznego**.

Dla modelu z przypadkowym przyspieszeniem:

$$
\mathbf{Q} = \begin{bmatrix}
\frac{\Delta t^4}{4} & 0 & \frac{\Delta t^3}{2} & 0 \\
0 & \frac{\Delta t^4}{4} & 0 & \frac{\Delta t^3}{2} \\
\frac{\Delta t^3}{2} & 0 & \Delta t^2 & 0 \\
0 & \frac{\Delta t^3}{2} & 0 & \Delta t^2
\end{bmatrix} \cdot \sigma_a^2
$$

Gdzie $\sigma_a^2$ to wariancja przyspieszenia (jak gwałtownie palec może zmienić kierunek).

**Dla Nintype:**
- Szybkie gesty → duże $\sigma_a$
- Precyzyjne pisanie → małe $\sigma_a$

---

## Macierz R — Szum Pomiaru

Macierz $\mathbf{R}$ reprezentuje **niepewność sensora dotykowego**:

$$
\mathbf{R} = \begin{bmatrix}
\sigma_{sensor}^2 & 0 \\
0 & \sigma_{sensor}^2
\end{bmatrix}
$$

Typowe wartości dla ekranu dotykowego: $\sigma_{sensor} \approx 2\text{-}5$ pikseli.

---

## Wizualizacja Działania

```
Czas:     t₀         t₁         t₂         t₃
          ↓          ↓          ↓          ↓
Pomiary:  ●          ●          ●          ●       (zaszumione)
          │         ╱│╲        ╱│╲        ╱│╲
          │       ╱  │  ╲    ╱  │  ╲    ╱  │  ╲
          ▼     ╱    ▼    ╲╱    ▼    ╲╱    ▼
Filtr:    ○────○────○────○────○────○────○          (wygładzone)
          │    │    │    │
          └────┴────┴────┘
          Elipsa kowariancji
          (kierunek i wielkość niepewności)
```

---

## Przykład Numeryczny

### Inicjalizacja

```
Stan początkowy:
x̂₀ = [100, 200, 0, 0]ᵀ    (pozycja 100,200 bez prędkości)

Kowariancja początkowa:
P₀ = diag([100, 100, 10, 10])  (niepewność pozycji i prędkości)

Parametry:
Δt = 16ms (60 FPS)
σₐ = 1000 px/s² (typowe przyspieszenie palca)
σ_sensor = 3 piksele
```

### Krok 1: Predykcja

```
Nowy pomiar: z₁ = [105, 198]

Predykcja stanu: x̂₁|₀ = A × x̂₀ = [100, 200, 0, 0]ᵀ
(pozycja bez zmian bo V=0)

Predykcja kowariancji: P₁|₀ = A P₀ Aᵀ + Q
(niepewność rośnie przez Q)
```

### Krok 2: Korekcja

```
Kalman Gain: K = P₁|₀ Hᵀ (H P₁|₀ Hᵀ + R)⁻¹

Innowacja: y = z₁ - H x̂₁|₀ = [105, 198] - [100, 200] = [5, -2]

Korekta stanu: x̂₁|₁ = x̂₁|₀ + K × y
(pozycja przesuwa się w stronę pomiaru, prędkość się aktualizuje)

Korekta kowariancji: P₁|₁ = (I - KH) P₁|₀
(niepewność maleje)
```

---

## Podsumowanie

| Symbol | Nazwa | Rola |
|--------|-------|------|
| $\mathbf{x}$ | Stan | Pozycja + prędkość palca |
| $\mathbf{P}$ | Kowariancja błędu | Niepewność estymacji |
| $\mathbf{A}$ | Macierz przejścia | Model ruchu |
| $\mathbf{H}$ | Macierz pomiaru | Co mierzymy |
| $\mathbf{Q}$ | Szum procesu | Niepewność modelu |
| $\mathbf{R}$ | Szum pomiaru | Niepewność sensora |
| $\mathbf{K}$ | Wzmocnienie Kalmana | Balans predykcja/pomiar |

### Dlaczego Kalman dla Nintype?

1. **Predykcja** — kompensuje 5-15ms opóźnienia touch pipeline
2. **Wygładzanie** — usuwa jitter bez opóźnienia (w przeciwieństwie do średniej kroczącej)
3. **Estymacja prędkości** — dla rozpoznawania swipe (bez różniczkowania = stabilność)
4. **Adaptacyjność** — automatycznie dostosowuje wagę pomiar vs model
