// ============================================================================
// benches/performance.rs - Benchmarki wydajnościowe
// ============================================================================
//
// Ten plik zawiera mikrobenchmarki dla kluczowych funkcji.
// Uruchom: cargo bench
//
// Wyniki zapisywane są w: target/criterion/
//
// ============================================================================

use criterion::{
    black_box, criterion_group, criterion_main,
    Criterion, BenchmarkId, Throughput,
};

use fl_native_rust::{
    trie::Trie,
    scoring::{score_candidates, ScoringConfig},
    kalman::KalmanFilter2D,
    resample::{resample_path, Point2D},
};

// ============================================================================
// Trie Benchmarks
// ============================================================================

/// Benchmarkuje wyszukiwanie słów w Trie.
///
/// ## Cel: < 16ms
///
/// 16ms = 1 frame przy 60 FPS. Jeśli wyszukiwanie trwa dłużej,
/// UI będzie lagować.
fn bench_trie_search(c: &mut Criterion) {
    // Przygotuj Trie z przykładowymi słowami
    let mut trie = Trie::new();
    
    // Załaduj ~10000 słów (symulacja słownika)
    let words = generate_word_list(10_000);
    for word in &words {
        trie.insert(word);
    }

    let mut group = c.benchmark_group("trie_search");
    
    // Benchmark: prefix search
    group.bench_function("prefix_5chars", |b| {
        b.iter(|| {
            let results = trie.prefix_search(black_box("progr"));
            black_box(results)
        })
    });

    // Benchmark: contains (exact match)
    group.bench_function("contains_exact", |b| {
        b.iter(|| {
            let found = trie.contains(black_box("programming"));
            black_box(found)
        })
    });

    // Benchmark: prefix search z limitem
    group.bench_function("prefix_with_limit_10", |b| {
        b.iter(|| {
            let results = trie.prefix_search_with_limit(black_box("pro"), 10);
            black_box(results)
        })
    });

    group.finish();
}

// ============================================================================
// Scoring Benchmarks
// ============================================================================

/// Benchmarkuje scoring kandydatów.
fn bench_scoring(c: &mut Criterion) {
    // Przygotuj kandydatów
    let candidates: Vec<(&str, f32, u32)> = vec![
        ("programming", 50.0, 1000),
        ("program", 30.0, 5000),
        ("progress", 80.0, 2000),
        ("project", 40.0, 4000),
        ("problem", 35.0, 6000),
        ("process", 45.0, 3500),
        ("product", 55.0, 2800),
        ("provide", 60.0, 2200),
        ("probably", 70.0, 1800),
        ("promise", 75.0, 1500),
    ];

    let config = ScoringConfig::default();

    let mut group = c.benchmark_group("scoring");

    // Benchmark: 10 kandydatów
    group.bench_function("10_candidates", |b| {
        b.iter(|| {
            let results = score_candidates(
                black_box(&candidates),
                black_box(8.0),
                black_box(10000),
                black_box(&config),
            );
            black_box(results)
        })
    });

    // Benchmark: 100 kandydatów
    let large_candidates: Vec<(&str, f32, u32)> = (0..100)
        .map(|i| {
            let word = Box::leak(format!("word{}", i).into_boxed_str());
            (word as &str, 30.0 + (i as f32), 1000 + i as u32)
        })
        .collect();

    group.bench_function("100_candidates", |b| {
        b.iter(|| {
            let results = score_candidates(
                black_box(&large_candidates),
                black_box(8.0),
                black_box(10000),
                black_box(&config),
            );
            black_box(results)
        })
    });

    group.finish();
}

// ============================================================================
// Kalman Filter Benchmarks
// ============================================================================

/// Benchmarkuje filtr Kalmana.
fn bench_kalman(c: &mut Criterion) {
    let mut group = c.benchmark_group("kalman");

    // Benchmark: predict + update cycle
    group.bench_function("predict_update", |b| {
        let mut kf = KalmanFilter2D::new(100.0, 100.0);
        let mut x = 100.0_f32;
        let mut y = 100.0_f32;

        b.iter(|| {
            x += 1.0;
            y += 0.5;
            kf.predict();
            let (sx, sy) = kf.update(black_box(x), black_box(y));
            black_box((sx, sy))
        })
    });

    // Benchmark: 60 punktów (1 sekunda @ 60 FPS)
    group.bench_function("60_points_1sec", |b| {
        b.iter(|| {
            let mut kf = KalmanFilter2D::new(100.0, 100.0);
            for i in 0..60 {
                let x = 100.0 + i as f32 * 5.0 + (i as f32 * 0.1).sin() * 3.0;
                let y = 100.0 + (i as f32 * 0.2).cos() * 10.0;
                kf.predict();
                let (sx, sy) = kf.update(x, y);
                black_box((sx, sy));
            }
        })
    });

    group.finish();
}

// ============================================================================
// Resample Benchmarks
// ============================================================================

/// Benchmarkuje resampling ścieżki.
fn bench_resample(c: &mut Criterion) {
    let mut group = c.benchmark_group("resample");

    // Przygotuj ścieżkę z 100 punktami
    let path: Vec<Point2D> = (0..100)
        .map(|i| {
            let t = i as f32 * 0.1;
            Point2D::new(
                100.0 + t * 30.0 + t.sin() * 5.0,
                100.0 + t.cos() * 20.0,
            )
        })
        .collect();

    // Benchmark: resample do 32 punktów
    group.bench_function("100_to_32", |b| {
        b.iter(|| {
            let resampled = resample_path(black_box(&path), black_box(32));
            black_box(resampled)
        })
    });

    // Benchmark: resample do 64 punktów
    group.bench_function("100_to_64", |b| {
        b.iter(|| {
            let resampled = resample_path(black_box(&path), black_box(64));
            black_box(resampled)
        })
    });

    group.finish();
}

// ============================================================================
// Full Pipeline Benchmark
// ============================================================================

/// Benchmarkuje cały pipeline wyszukiwania słów.
///
/// ## Cel: < 16ms łącznie
///
/// Pipeline:
/// 1. Kalman smooth    ~0.1ms
/// 2. Resample         ~0.05ms
/// 3. Trie search      ~1-5ms
/// 4. Scoring          ~0.5ms
/// ─────────────────────────────
/// Łącznie:            < 16ms ✓
fn bench_full_pipeline(c: &mut Criterion) {
    // Przygotuj dane
    let mut trie = Trie::new();
    let words = generate_word_list(10_000);
    for word in &words {
        trie.insert(word);
    }

    let config = ScoringConfig::default();

    c.bench_function("full_pipeline", |b| {
        b.iter(|| {
            // 1. Symuluj raw points (60 punktów)
            let raw_points: Vec<(f32, f32)> = (0..60)
                .map(|i| {
                    let t = i as f32;
                    (100.0 + t * 5.0, 100.0 + (t * 0.1).sin() * 10.0)
                })
                .collect();

            // 2. Kalman smooth
            let mut kf = KalmanFilter2D::new(raw_points[0].0, raw_points[0].1);
            let smoothed: Vec<Point2D> = raw_points.iter()
                .map(|&(x, y)| {
                    kf.predict();
                    let (sx, sy) = kf.update(x, y);
                    Point2D::new(sx, sy)
                })
                .collect();

            // 3. Resample
            let resampled = resample_path(&smoothed, 32);

            // 4. Trie search
            let candidates = trie.prefix_search_with_limit("pro", 20);

            // 5. Scoring (mock DTW distances)
            let scored_candidates: Vec<(&str, f32, u32)> = candidates
                .iter()
                .enumerate()
                .map(|(i, word)| (word.as_str(), 30.0 + i as f32 * 5.0, 1000_u32))
                .collect();

            let results = score_candidates(&scored_candidates, 7.0, 10000, &config);
            
            black_box(results)
        })
    });
}

// ============================================================================
// Helper Functions
// ============================================================================

/// Generuje listę słów do testów.
fn generate_word_list(count: usize) -> Vec<String> {
    let prefixes = ["pro", "pre", "un", "re", "dis", "en", "ex", "in", "im", "con"];
    let suffixes = ["tion", "ing", "ed", "er", "est", "ly", "ness", "ment", "able", "ful"];
    let roots = [
        "gram", "ject", "duce", "cess", "side", "port", "form", "vent", "tain", "vert",
        "struct", "press", "vide", "clude", "sume", "ceive", "tract", "spect", "scribe", "mit",
    ];

    let mut words = Vec::with_capacity(count);
    let mut idx = 0;

    while words.len() < count {
        for prefix in &prefixes {
            for root in &roots {
                for suffix in &suffixes {
                    if words.len() >= count {
                        break;
                    }
                    words.push(format!("{}{}{}", prefix, root, suffix));
                    idx += 1;
                }
            }
        }
        
        // Jeśli wygenerowaliśmy za mało, dodaj warianty z liczbami
        if words.len() < count {
            for i in 0..(count - words.len()).min(1000) {
                words.push(format!("word{}", idx + i));
            }
        }
    }

    words.truncate(count);
    words
}

// ============================================================================
// Criterion Configuration
// ============================================================================

criterion_group!(
    benches,
    bench_trie_search,
    bench_scoring,
    bench_kalman,
    bench_resample,
    bench_full_pipeline,
);

criterion_main!(benches);
