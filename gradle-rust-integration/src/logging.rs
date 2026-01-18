// ============================================================================
// logging.rs - Moduł logowania dla Android Logcat
// ============================================================================
//
// Ten moduł zapewnia integrację logów Rust z Android Logcat.
//
// UŻYCIE:
//   use crate::logging;
//   
//   logging::init();  // Wywołaj RAZ przy starcie
//   
//   log::info!("Informacja");
//   log::warn!("Ostrzeżenie");
//   log::error!("Błąd!");
//   log::debug!("Debug info");
//   log::trace!("Szczegółowe ślady");
//
// W Logcat zobaczysz:
//   D/NintypeRust: Debug info
//   I/NintypeRust: Informacja
//   W/NintypeRust: Ostrzeżenie
//   E/NintypeRust: Błąd!
//
// ============================================================================

use log::LevelFilter;
use std::sync::Once;

/// Tag używany w Android Logcat
pub const LOG_TAG: &str = "NintypeRust";

/// Zapewnia jednokrotną inicjalizację loggera
static INIT: Once = Once::new();

/// Inicjalizuje logger dla Android Logcat.
///
/// Bezpieczne do wielokrotnego wywołania - inicjalizacja nastąpi tylko raz.
///
/// # Przykład
///
/// ```rust
/// use crate::logging;
///
/// // Wywołaj na starcie aplikacji (np. w JNI_OnLoad lub przy pierwszym użyciu)
/// logging::init();
///
/// // Teraz możesz logować
/// log::info!("Aplikacja uruchomiona!");
/// ```
pub fn init() {
    INIT.call_once(|| {
        init_logger_internal();
    });
}

/// Wewnętrzna funkcja inicjalizacji (platform-specific)
#[cfg(target_os = "android")]
fn init_logger_internal() {
    use android_logger::Config;
    
    android_logger::init_once(
        Config::default()
            // Tag widoczny w Logcat
            .with_tag(LOG_TAG)
            // Maksymalny poziom logów
            // Debug = pokazuj debug i wyżej (info, warn, error)
            // Trace = pokazuj wszystko
            .with_max_level(LevelFilter::Debug)
    );
    
    log::info!("🦀 {} logger initialized", LOG_TAG);
}

/// Fallback dla nie-Android (np. testy na PC)
#[cfg(not(target_os = "android"))]
fn init_logger_internal() {
    // Na PC używamy prostego loggera do stdout
    // Możesz użyć env_logger dla pełnej funkcjonalności
    
    // Prosty fallback - tylko print
    struct SimpleLogger;
    
    impl log::Log for SimpleLogger {
        fn enabled(&self, metadata: &log::Metadata) -> bool {
            metadata.level() <= log::Level::Debug
        }
        
        fn log(&self, record: &log::Record) {
            if self.enabled(record.metadata()) {
                println!(
                    "[{}] {}: {}",
                    record.level(),
                    record.target(),
                    record.args()
                );
            }
        }
        
        fn flush(&self) {}
    }
    
    static LOGGER: SimpleLogger = SimpleLogger;
    
    if log::set_logger(&LOGGER).is_ok() {
        log::set_max_level(LevelFilter::Debug);
        log::info!("🦀 {} logger initialized (stdout mode)", LOG_TAG);
    }
}

// ============================================================================
// MAKRA POMOCNICZE
// ============================================================================

/// Loguje informację z automatycznym tagiem modułu.
///
/// # Przykład
/// ```rust
/// nintype_info!("Przetworzono {} gestów", count);
/// ```
#[macro_export]
macro_rules! nintype_info {
    ($($arg:tt)*) => {
        log::info!(target: $crate::logging::LOG_TAG, $($arg)*)
    };
}

/// Loguje ostrzeżenie.
#[macro_export]
macro_rules! nintype_warn {
    ($($arg:tt)*) => {
        log::warn!(target: $crate::logging::LOG_TAG, $($arg)*)
    };
}

/// Loguje błąd.
#[macro_export]
macro_rules! nintype_error {
    ($($arg:tt)*) => {
        log::error!(target: $crate::logging::LOG_TAG, $($arg)*)
    };
}

/// Loguje debug info.
#[macro_export]
macro_rules! nintype_debug {
    ($($arg:tt)*) => {
        log::debug!(target: $crate::logging::LOG_TAG, $($arg)*)
    };
}

/// Loguje trace (bardzo szczegółowe).
#[macro_export]
macro_rules! nintype_trace {
    ($($arg:tt)*) => {
        log::trace!(target: $crate::logging::LOG_TAG, $($arg)*)
    };
}

// ============================================================================
// TESTY
// ============================================================================
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_init_multiple_times() {
        // Powinno być bezpieczne do wielokrotnego wywołania
        init();
        init();
        init();
        
        log::info!("Test log after multiple init calls");
    }
    
    #[test]
    fn test_log_tag() {
        assert_eq!(LOG_TAG, "NintypeRust");
    }
}
