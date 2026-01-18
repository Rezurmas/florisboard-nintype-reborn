# Jak Działa Logowanie Rust → Android Logcat

## Przegląd Architektury

```
┌─────────────────────────────────────────────────────────────────┐
│                        KOD RUST                                 │
│  log::info!("Hello")  →  log::__private_api_log()               │
└─────────────────────────────┬───────────────────────────────────┘
                              │
                              ▼
┌─────────────────────────────────────────────────────────────────┐
│                   CRATE: log (fasada)                           │
│  Interfejs logowania niezależny od backendu                     │
│  info!(), warn!(), error!(), debug!(), trace!()                 │
└─────────────────────────────┬───────────────────────────────────┘
                              │
                              ▼
┌─────────────────────────────────────────────────────────────────┐
│               CRATE: android_logger (backend)                   │
│  Implementuje trait log::Log                                    │
│  Przekazuje logi do Android NDK                                 │
└─────────────────────────────┬───────────────────────────────────┘
                              │
                              ▼
┌─────────────────────────────────────────────────────────────────┐
│                    ANDROID NDK (liblog.so)                      │
│  __android_log_write(priority, tag, message)                    │
└─────────────────────────────┬───────────────────────────────────┘
                              │
                              ▼
┌─────────────────────────────────────────────────────────────────┐
│                      ANDROID LOGCAT                             │
│  D/NintypeRust: Hello                                           │
└─────────────────────────────────────────────────────────────────┘
```

---

## Dlaczego println!() Nie Działa na Android?

### Problem: Brak stdout/stderr

Android nie ma standardowych strumieni wyjścia:
- `println!()` → pisze do stdout → **ZNIKA W NICOŚĆ**
- `eprintln!()` → pisze do stderr → **ZNIKA W NICOŚĆ**

Proces Android nie ma przyłączonego terminala (TTY), więc standardowe strumienie nie są podłączone do niczego.

### Rozwiązanie: liblog.so

Android NDK dostarcza bibliotekę `liblog.so` z funkcją:

```c
// android/log.h
int __android_log_write(int priority, const char* tag, const char* message);
```

Ta funkcja:
1. Formatuje wiadomość
2. Wysyła do systemowego demona `logd`
3. `logd` zapisuje do ring buffer
4. `adb logcat` czyta z ring buffer

---

## Mapowanie Poziomów Logowania

| Rust (log crate) | Android Priority | Logcat Filter |
|------------------|------------------|---------------|
| `trace!()` | ANDROID_LOG_VERBOSE | V/ |
| `debug!()` | ANDROID_LOG_DEBUG | D/ |
| `info!()` | ANDROID_LOG_INFO | I/ |
| `warn!()` | ANDROID_LOG_WARN | W/ |
| `error!()` | ANDROID_LOG_ERROR | E/ |

---

## Jak android_logger Działa Pod Maską

### 1. Inicjalizacja

```rust
// logging.rs
android_logger::init_once(
    Config::default()
        .with_tag("NintypeRust")     // Tag widoczny w Logcat
        .with_max_level(LevelFilter::Debug)
);
```

`init_once()`:
1. Tworzy strukturę `AndroidLogger`
2. Rejestruje ją jako globalny logger przez `log::set_logger()`
3. Zapewnia jednokrotną inicjalizację (kolejne wywołania są ignorowane)

### 2. Formatowanie Wiadomości

Gdy wywołasz `info!("Hello {}", name)`:

```rust
// Makro log::info! rozwija się do:
log::__private_api_log(
    format_args!("Hello {}", name),  // Formatowanie leniwe
    log::Level::Info,
    &("module_path", "NintypeRust", "file.rs", 42)
);
```

### 3. Przekazanie do NDK

`AndroidLogger` implementuje trait `log::Log`:

```rust
impl log::Log for AndroidLogger {
    fn log(&self, record: &Record) {
        // Konwersja poziomu Rust → Android
        let priority = match record.level() {
            Level::Error => android_log_priority_ANDROID_LOG_ERROR,
            Level::Warn => android_log_priority_ANDROID_LOG_WARN,
            Level::Info => android_log_priority_ANDROID_LOG_INFO,
            Level::Debug => android_log_priority_ANDROID_LOG_DEBUG,
            Level::Trace => android_log_priority_ANDROID_LOG_VERBOSE,
        };
        
        // Wywołanie FFI do liblog.so
        unsafe {
            __android_log_write(
                priority as i32,
                self.tag.as_ptr(),      // "NintypeRust\0"
                message.as_ptr()         // "Hello World\0"
            );
        }
    }
}
```

### 4. Wyświetlenie w Logcat

```bash
adb logcat -s NintypeRust:D
```

Wynik:
```
D/NintypeRust( 1234): Hello World
│ │            │      │
│ │            │      └── Wiadomość
│ │            └── PID procesu
│ └── Tag (nasz "NintypeRust")
└── Poziom (D=Debug, I=Info, W=Warn, E=Error)
```

---

## Użycie w Twoim Kodzie

### Podstawowe makra (z crate log)

```rust
use log::{debug, info, warn, error};

// Inicjalizuj raz na starcie
crate::logging::init();

// Używaj jak println!
debug!("Szczegółowe info dla devów");
info!("Normalna informacja");
warn!("Ostrzeżenie: {}", problem);
error!("Błąd krytyczny: {:?}", error);
```

### Niestandardowe makra (z naszego modułu)

```rust
// Te makra automatycznie ustawiają target na "NintypeRust"
nintype_debug!("Debug message");
nintype_info!("Info: {}", data);
nintype_warn!("Warning!");
nintype_error!("Error: {}", e);
```

---

## Filtrowanie w Logcat

### Android Studio
1. Otwórz panel **Logcat**
2. W polu filtra wpisz: `tag:NintypeRust`
3. Wybierz poziom: **Debug** lub wyższy

### Terminal (adb)

```bash
# Tylko nasze logi
adb logcat -s NintypeRust:D

# Nasze logi + błędy systemu
adb logcat NintypeRust:D *:E

# Wyczyść bufor i zacznij od nowa
adb logcat -c && adb logcat -s NintypeRust:D
```

---

## Wydajność

### Czy logowanie spowalnia aplikację?

**Krótka odpowiedź**: Minimalnie, ale warto być ostrożnym.

**Szczegóły**:
- `log::debug!()` z wyłączonym Debug level = **zero cost** (kompilator usuwa kod)
- Aktywne logowanie = ~1-5μs na wpis (zależnie od długości)
- `format!()` wewnątrz makra = alokacja na stercie

**Best practices**:
```rust
// ✅ Dobre - leniwe formatowanie
debug!("Processing {} items", count);

// ❌ Złe - formatowanie zawsze wykonane
debug!("{}", format!("Processing {} items", count));

// ✅ Dobre - sprawdzenie przed ciężką operacją
if log::log_enabled!(log::Level::Debug) {
    let expensive = calculate_stats();
    debug!("Stats: {:?}", expensive);
}
```

---

## Podsumowanie

| Komponent | Rola |
|-----------|------|
| `log` crate | Fasada - definiuje makra `info!`, etc. |
| `android_logger` | Backend - wysyła do liblog.so |
| `liblog.so` | NDK library - komunikacja z logd |
| `logd` | System daemon - zarządza ring buffer |
| `adb logcat` | Narzędzie - czyta logi z urządzenia |
