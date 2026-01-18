# 📊 Przewodnik po Benchmarkach i Flamegraph

Ten dokument wyjaśnia jak interpretować wyniki benchmarków i flamegraphs.

## Uruchamianie benchmarków

```bash
# Uruchom wszystkie benchmarki
cargo bench

# Uruchom konkretną grupę
cargo bench trie_search

# Z raportami HTML
cargo bench -- --save-baseline my_baseline
```

Wyniki zapisywane są w `target/criterion/`.

---

## 📈 Interpretacja wyników Criterion

### Przykładowy output

```
trie_search/prefix_5chars
                        time:   [1.234 ms 1.256 ms 1.280 ms]
                        change: [-2.15% +0.42% +3.01%] (p = 0.72 > 0.05)
                        No change in performance detected.
```

### Co oznaczają liczby?

| Wartość | Znaczenie |
|---------|-----------|
| `1.234 ms` | Dolna granica (2.5 percentyl) |
| `1.256 ms` | **Średnia** (najważniejsza!) |
| `1.280 ms` | Górna granica (97.5 percentyl) |

### Interpretacja `change`

```
change: [-2.15% +0.42% +3.01%]
         ↓       ↓       ↓
      najlepszy środek najgorszy
```

- **Zielone** (`[-5.2% -3.1% -1.2%]`) → Przyspieszenie! ✅
- **Czerwone** (`[+1.2% +3.1% +5.2%]`) → Spowolnienie! ❌
- **Szare** → Brak istotnej zmiany

### Cel wydajności: < 16ms

```
✅ trie_search:     1.2ms   ████░░░░░░░░░░░░ OK
✅ scoring:         0.5ms   ██░░░░░░░░░░░░░░ OK
✅ kalman:          0.1ms   ░░░░░░░░░░░░░░░░ OK
❌ slow_function:  25.0ms   ████████████████ OPTYMALIZUJ!
                            └── 16ms
```

---

## 🔥 Jak czytać Flamegraph

Flamegraph to wizualizacja stosu wywołań funkcji.

### Struktura

```
        ┌───────────────────────────────────────────────┐
        │                    main()                      │  Punkt wejścia
        ├─────────────────────────┬─────────────────────┤
        │     process_gesture()   │   render_ui()       │  Funkcje wywoływane z main
        ├──────────┬──────────────┼─────────────────────┤
        │trie_search│  scoring()  │                     │  Funkcje zagnieżdżone
        ├──────────┴──────────────┤                     │
        │     prefix_lookup()     │                     │  Najgłębsze wywołania
        └──────────────────────────────────────────────-┘
         ▲                                             ▲
         │                                             │
    Szerokość = czas CPU                           Niewiele czasu
```

### Zasady czytania

1. **Szerokość = czas**
   - Im szersza ramka, tym więcej czasu CPU zużywa funkcja
   - Szerokie ramki = potencjalne miejsca do optymalizacji

2. **Wysokość = głębokość stosu**
   - Dno = `main()` lub punkt wejścia
   - Góra = najgłębsze zagnieżdżenie

3. **Kolor = grupa funkcji**
   - Czerwony/żółty: gorące ścieżki (dużo CPU)
   - Niebieski/zielony: IO lub oczekiwanie
   - Szary: funkcje systemowe

### Przykład analizy

```
Flamegraph:

┌──────────────────────────────────────────────────────────────────┐
│                         find_word() 100%                         │
├────────────────────────────────────┬────────────────────────────-┤
│         trie.prefix_search() 60%   │    score_candidates() 30%   │
├───────────────────┬────────────────┼──────────────────────────────┤
│ iterate_nodes 35% │ match_char 25% │ softmax() 20% │ sort() 10%  │
└───────────────────┴────────────────┴──────────────-┴─────────────┘
```

**Wnioski:**
1. `trie.prefix_search()` zajmuje 60% czasu → główne miejsce do optymalizacji
2. W tym `iterate_nodes` (35%) jest najwolniejsze → sprawdź tę funkcję
3. `softmax()` (20%) → może warto użyć przybliżenia SIMD

---

## 🛠️ Generowanie Flamegraph

### Na Windows (z `cargo-flamegraph`)

```powershell
# Instalacja
cargo install flamegraph

# Generowanie (wymaga uprawnień administratora)
cargo flamegraph --bench performance

# Wynik: flamegraph.svg
```

### Na Linux/Mac

```bash
cargo flamegraph --bench performance
```

### Alternatywa: perf + inferno

```bash
# Linux
perf record --call-graph dwarf cargo bench
perf script | inferno-collapse-perf | inferno-flamegraph > flame.svg
```

---

## 📌 Checklist optymalizacji

Gdy benchmark przekracza 16ms:

1. **Wygeneruj flamegraph**
   ```bash
   cargo flamegraph --bench performance
   ```

2. **Znajdź najszersze ramki** (funkcje zużywające najwięcej CPU)

3. **Sprawdź częste wzorce problemów:**

| Problem | Objaw w flamegraph | Rozwiązanie |
|---------|-------------------|-------------|
| Alokacje | Szerokie `malloc`/`drop` | Object pooling |
| Clone | Dużo `clone()` | Użyj `&` lub `Cow` |
| Sortowanie | `sort()` zabiera 20%+ | Użyj `select_nth` |
| Hashing | Dużo `hash()` | Lepszy hasher (FxHash) |
| Iteracja | Dużo `iter().collect()` | Iterator chains |

4. **Po optymalizacji: porównaj z baseline**
   ```bash
   cargo bench -- --baseline before_optimization
   ```

---

## 🎯 Przykład: optymalizacja Trie search

### Przed (20ms)
```rust
fn prefix_search(&self, prefix: &str) -> Vec<String> {
    let mut results = vec![];
    self.collect_all(prefix, &mut results); // Zbiera WSZYSTKIE
    results
}
```

### Flamegraph pokazuje:
```
┌────────────────────────────────────────┐
│          collect_all() 85%             │ ← Problem!
├────────────────────────────────────────┤
│    vec.push().clone() 60%              │ ← Dużo alokacji
└────────────────────────────────────────┘
```

### Po optymalizacji (2ms)
```rust
fn prefix_search_with_limit(&self, prefix: &str, limit: usize) -> Vec<String> {
    let mut results = Vec::with_capacity(limit);
    self.collect_limited(prefix, &mut results, limit); // LIMIT!
    results
}
```

### Wynik: 10x szybciej! ✅

---

## 📊 Raporty HTML

Criterion generuje interaktywne raporty HTML:

```
target/criterion/report/index.html
```

Zawierają:
- Wykresy rozkładu czasów
- Porównania z poprzednimi run'ami
- Wykresy regresji
- Analiza zmienności
