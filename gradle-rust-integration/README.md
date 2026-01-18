<p align="center">
  <img src="docs/assets/nintype_logo.svg" alt="Nintype Reborn" width="400"/>
</p>

<h1 align="center">Nintype Reborn</h1>

<p align="center">
  <strong>🦀 A Research-Grade Gesture Keyboard Engine</strong><br>
  <em>Reimagining swipe typing with Rust-powered algorithms and open science</em>
</p>

<p align="center">
  <a href="#philosophy">Philosophy</a> •
  <a href="#architecture">Architecture</a> •
  <a href="#getting-started">Getting Started</a> •
  <a href="#scientific-references">Scientific References</a> •
  <a href="#contributing">Contributing</a>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/rust-1.75+-orange?logo=rust" alt="Rust 1.75+"/>
  <img src="https://img.shields.io/badge/kotlin-1.9+-purple?logo=kotlin" alt="Kotlin 1.9+"/>
  <img src="https://img.shields.io/badge/android-API%2026+-green?logo=android" alt="Android API 26+"/>
  <img src="https://img.shields.io/badge/license-Apache%202.0-blue" alt="Apache 2.0"/>
</p>

---

## 🎯 What is Nintype Reborn?

Nintype Reborn is an **open-source gesture recognition engine** designed for next-generation mobile keyboards. It enables **dual-finger swipe typing** — a paradigm where users can type with both thumbs simultaneously, achieving typing speeds of up to **130+ WPM**.

This project is built on **FlorisBoard**, extending it with a high-performance Rust core that handles:

- **Real-time gesture recognition** using Dynamic Time Warping (DTW)
- **Noise reduction** through Extended Kalman Filtering
- **Ultra-fast dictionary lookup** via optimized Trie data structures
- **Concurrent dual-finger processing** with lock-free algorithms

---

## 🧭 Philosophy

### Why Open Source?

> *"The best way to predict the future is to invent it."* — Alan Kay

Gesture typing is a **solved problem** in corporate labs, yet remains **opaque to researchers and enthusiasts**. The algorithms behind GBoard, SwiftKey, and the original Nintype are proprietary black boxes. This creates three fundamental issues:

1. **Scientific Reproducibility Crisis**: Published papers on gesture decoding cannot be verified or extended
2. **Accessibility Gap**: The deaf community, motor-impaired users, and multilingual speakers lack customizable input methods
3. **Innovation Stagnation**: Without open implementations, the field has stagnated since 2015

Nintype Reborn exists to **democratize gesture input research**. Every algorithm is documented, every parameter is configurable, and every improvement is shared.

### Why Rust?

We chose Rust not because it's trendy, but because gesture recognition demands it:

| Requirement | Why Rust Excels |
|-------------|-----------------|
| **< 16ms latency** | Zero-cost abstractions, no GC pauses |
| **Memory safety** | No UAF, no buffer overflows, no data races |
| **Parallelism** | Fearless concurrency with `Send`/`Sync` |
| **FFI** | First-class C interop for Android NDK |
| **Correctness** | Type system catches bugs at compile time |

Traditional mobile development (Java/Kotlin) suffers from **garbage collection pauses** that destroy the tactile feedback loop. Users can *feel* a 20ms delay. Rust guarantees deterministic performance.

> *"Systems programming is programming where the programmer is mindful of memory — where it goes, when it's freed, and whether it's still valid."*  
> — Steve Klabnik, The Rust Programming Language

### Why FlorisBoard?

FlorisBoard is the **only truly open-source keyboard** that provides:
- Full Android IME implementation
- Active development community
- Apache 2.0 license (commercial-friendly)
- Kotlin/Compose modern architecture

By building on FlorisBoard, we avoid reinventing the wheel on UI, settings, and Android integration — focusing purely on the recognition engine.

---

## 🏗️ Architecture

```
┌──────────────────────────────────────────────────────────────────────────────┐
│                            ANDROID APPLICATION LAYER                         │
│  FlorisBoard (Kotlin)    │    Nintype Settings UI    │    Gesture Trail View │
├──────────────────────────────────────────────────────────────────────────────┤
│                              JNI BRIDGE (NativeCore.kt)                       │
│  • Touch event marshalling          • Word candidate retrieval               │
│  • Key layout synchronization       • Settings propagation                   │
├──────────────────────────────────────────────────────────────────────────────┤
│                            RUST NATIVE ENGINE (fl_native_rust)                │
│                                                                              │
│  ┌──────────────┐  ┌──────────────┐  ┌──────────────┐  ┌──────────────┐     │
│  │   Kalman     │  │   Resample   │  │     Trie     │  │   Scoring    │     │
│  │  Filter 2D   │  │    Engine    │  │  Dictionary  │  │    Engine    │     │
│  │              │  │              │  │              │  │              │     │
│  │ • Noise      │  │ • Uniform    │  │ • O(L)       │  │ • DTW        │     │
│  │   rejection  │  │   spacing    │  │   prefix     │  │ • Shape      │     │
│  │ • Prediction │  │ • Bézier     │  │   search     │  │ • Frequency  │     │
│  │              │  │   smoothing  │  │ • 100k words │  │ • Length     │     │
│  └──────┬───────┘  └──────┬───────┘  └──────┬───────┘  └──────┬───────┘     │
│         │                 │                 │                 │              │
│         └─────────────────┴────────┬────────┴─────────────────┘              │
│                                    │                                         │
│                      ┌─────────────▼─────────────┐                          │
│                      │    Dual Search Manager    │                          │
│                      │  • Concurrent processing  │                          │
│                      │  • Lock-free channels     │                          │
│                      │  • Async word lookup      │                          │
│                      └───────────────────────────┘                          │
└──────────────────────────────────────────────────────────────────────────────┘
```

### Module Overview

| Module | Purpose | Key Algorithm |
|--------|---------|---------------|
| `kalman` | Touch point filtering | Extended Kalman Filter (2D) |
| `resample` | Path normalization | Uniform arc-length resampling |
| `trie` | Dictionary storage | Prefix tree with frequency ranking |
| `scoring` | Candidate ranking | Weighted DTW + n-gram LM |
| `key_layout` | Keyboard geometry | Dynamic layout adaptation |
| `dual_search` | Parallel recognition | Lock-free MPSC channels |
| `state` | Gesture tracking | RwLock-based state machine |

---

## 🚀 Getting Started

### Prerequisites

```bash
# Rust toolchain (stable channel)
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
rustup default stable

# Android NDK (via Android Studio)
# Required: NDK 26.1.10909125 or newer

# Android targets
rustup target add aarch64-linux-android
rustup target add armv7-linux-androideabi
rustup target add x86_64-linux-android
rustup target add i686-linux-android
```

### Building the Rust Core

```bash
# Clone the repository
git clone https://github.com/nintype-reborn/nintype-reborn.git
cd nintype-reborn/gradle-rust-integration

# Build (desktop, for development)
cargo build

# Run tests
cargo test

# Generate documentation
cargo doc --open

# Run benchmarks
cargo bench
```

### Integrating with FlorisBoard

1. Clone FlorisBoard into the parent directory
2. Symlink the `gradle-rust-integration` folder into `lib/native/src/main/rust/`
3. Build via Android Studio: `./gradlew assembleDebug`

```bash
# Full integration build
./gradlew :lib:native:externalNativeBuildDebug
```

### Project Structure

```
nintype-reborn/
├── gradle-rust-integration/     # ← You are here
│   ├── src/                     # Rust source code
│   │   ├── lib.rs               # JNI exports
│   │   ├── kalman.rs            # Kalman filter implementation
│   │   ├── trie.rs              # Prefix tree
│   │   └── ...
│   ├── tests/                   # Integration tests
│   ├── benches/                 # Performance benchmarks
│   ├── Cargo.toml               # Rust manifest
│   └── CMakeLists.txt           # Android NDK build
├── docs/                        # Documentation
└── README.md                    # This file
```

---

## 📚 Scientific References

This project implements algorithms from peer-reviewed research. Key papers:

### Gesture Recognition

1. **Kristensson, P. O., & Zhai, S.** (2004). SHARK²: A Large Vocabulary Shorthand Writing System for Pen-Based Computers. *Proceedings of UIST '04*, 43-52.  
   [DOI: 10.1145/1029632.1029640](https://doi.org/10.1145/1029632.1029640)  
   *Foundational work on shape-based word recognition*

2. **Zhai, S., & Kristensson, P. O.** (2012). The Word-Gesture Keyboard: Reimagining Keyboard Interaction. *Communications of the ACM*, 55(9), 91-101.  
   [DOI: 10.1145/2330667.2330689](https://doi.org/10.1145/2330667.2330689)  
   *Comprehensive overview of gesture keyboard design*

3. **Findlater, L., et al.** (2012). Age-Related Differences in Performance with Touchscreens Compared to Traditional Mouse Input. *CHI '12*, 343-346.  
   [DOI: 10.1145/2207676.2207729](https://doi.org/10.1145/2207676.2207729)  
   *Accessibility considerations for gesture input*

### Dynamic Time Warping

4. **Sakoe, H., & Chiba, S.** (1978). Dynamic Programming Algorithm Optimization for Spoken Word Recognition. *IEEE Transactions on Acoustics, Speech, and Signal Processing*, 26(1), 43-49.  
   [DOI: 10.1109/TASSP.1978.1163055](https://doi.org/10.1109/TASSP.1978.1163055)  
   *Original DTW paper — foundational for gesture matching*

5. **Keogh, E., & Ratanamahatana, C. A.** (2005). Exact Indexing of Dynamic Time Warping. *Knowledge and Information Systems*, 7(3), 358-386.  
   [DOI: 10.1007/s10115-004-0154-9](https://doi.org/10.1007/s10115-004-0154-9)  
   *DTW optimization techniques*

### Kalman Filtering

6. **Kalman, R. E.** (1960). A New Approach to Linear Filtering and Prediction Problems. *Journal of Basic Engineering*, 82(1), 35-45.  
   [DOI: 10.1115/1.3662552](https://doi.org/10.1115/1.3662552)  
   *Original Kalman filter paper*

7. **LaViola, J. J.** (2003). An Experiment Comparing Double Exponential Smoothing and Kalman Filter-Based Predictive Tracking Algorithms. *IEEE VR '03*, 283-284.  
   [DOI: 10.1109/VR.2003.1191158](https://doi.org/10.1109/VR.2003.1191158)  
   *Comparison of filtering techniques for touch input*

### Data Structures

8. **Fredkin, E.** (1960). Trie Memory. *Communications of the ACM*, 3(9), 490-499.  
   [DOI: 10.1145/367390.367400](https://doi.org/10.1145/367390.367400)  
   *Original trie data structure*

9. **Brass, P.** (2008). *Advanced Data Structures*. Cambridge University Press.  
   ISBN: 978-0-521-88037-4  
   *Comprehensive reference for tree-based structures*

---

## 🤝 Contributing

We welcome contributions from researchers, developers, and enthusiasts!

### Good First Issues
- [ ] Add language support (currently English only)
- [ ] Implement word prediction (next word suggestion)
- [ ] Create benchmark dataset for gesture accuracy
- [ ] Write more comprehensive unit tests

### Research Contributions
- Novel gesture recognition algorithms
- Accessibility improvements
- Performance optimizations
- Multilingual support

### How to Contribute

1. **Fork** the repository
2. **Create** a feature branch: `git checkout -b feature/amazing-algorithm`
3. **Implement** your changes with tests
4. **Run** the test suite: `cargo test`
5. **Lint** your code: `cargo clippy`
6. **Submit** a pull request

### Code Standards
- All public functions must have documentation
- Minimum 80% test coverage for new code
- Follow Rust naming conventions
- No `unsafe` without justification

---

## 📄 License

This project is licensed under the **Apache License 2.0** — see the [LICENSE](LICENSE) file for details.

```
Copyright 2024 Nintype Reborn Contributors

Licensed under the Apache License, Version 2.0 (the "License");
you may not use this file except in compliance with the License.
You may obtain a copy of the License at

    http://www.apache.org/licenses/LICENSE-2.0
```

---

## 🙏 Acknowledgments

- **FlorisBoard** — for the amazing open-source keyboard foundation
- **Nintype (Original)** — for pioneering dual-finger gesture typing
- **The Rust Community** — for building the best systems programming language
- **Academic Researchers** — whose papers made this project possible

---

<p align="center">
  <em>Built with 🦀 and ❤️ by the Nintype Reborn community</em>
</p>

<p align="center">
  <a href="https://github.com/nintype-reborn/nintype-reborn">GitHub</a> •
  <a href="https://github.com/nintype-reborn/nintype-reborn/discussions">Discussions</a> •
  <a href="https://github.com/nintype-reborn/nintype-reborn/issues">Issues</a>
</p>
