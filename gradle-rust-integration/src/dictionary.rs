// ============================================================================
// dictionary.rs - Parser i loader słownika z obsługą błędów
// ============================================================================
//
// Ten moduł parsuje słownik przesłany z Kotlin i buduje Trie w pamięci.
// Obsługuje różne formaty i zapewnia bezpieczne ładowanie (panic catching).
//
// ============================================================================

use std::panic::{self, AssertUnwindSafe};
use std::io::{BufRead, Cursor};
use crate::trie::Trie;

/// Wynik parsowania słownika.
#[derive(Debug)]
pub enum DictionaryLoadResult {
    /// Sukces - Trie gotowe do użycia
    Success {
        trie: Trie,
        word_count: usize,
        load_time_ms: u64,
    },
    /// Błąd parsowania
    ParseError {
        message: String,
        line_number: Option<usize>,
    },
    /// Panic podczas parsowania (złapany)
    PanicError {
        message: String,
    },
}

/// Format słownika.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DictionaryFormat {
    /// Jedno słowo na linię
    /// ```text
    /// apple
    /// banana
    /// cherry
    /// ```
    PlainText,
    
    /// Słowo + częstość rozdzielone tabulatorem
    /// ```text
    /// the	1000000
    /// be	500000
    /// and	450000
    /// ```
    FrequencyTabSeparated,
    
    /// Format CSV: słowo,częstość
    FrequencyCsv,
}

/// Konfiguracja parsera słownika.
#[derive(Debug, Clone)]
pub struct DictionaryConfig {
    /// Format pliku
    pub format: DictionaryFormat,
    /// Minimalna długość słowa (krótsze są ignorowane)
    pub min_word_length: usize,
    /// Maksymalna długość słowa
    pub max_word_length: usize,
    /// Czy konwertować do lowercase
    pub lowercase: bool,
    /// Czy logować postęp
    pub verbose: bool,
}

impl Default for DictionaryConfig {
    fn default() -> Self {
        Self {
            format: DictionaryFormat::PlainText,
            min_word_length: 1,
            max_word_length: 50,
            lowercase: true,
            verbose: false,
        }
    }
}

/// Parsuje słownik z ciągu bajtów i buduje Trie.
///
/// # Bezpieczeństwo
///
/// Ta funkcja łapie panics i zwraca je jako `PanicError`.
/// Jest bezpieczna do wywołania z JNI.
///
/// # Argumenty
///
/// * `data` — surowe bajty słownika (UTF-8)
/// * `config` — konfiguracja parsera
///
/// # Zwraca
///
/// `DictionaryLoadResult` z Trie lub błędem.
pub fn parse_dictionary(data: &[u8], config: &DictionaryConfig) -> DictionaryLoadResult {
    let start_time = std::time::Instant::now();
    
    // Wrap w panic catcher
    let result = panic::catch_unwind(AssertUnwindSafe(|| {
        parse_dictionary_internal(data, config)
    }));
    
    match result {
        Ok(Ok((trie, word_count))) => {
            let load_time_ms = start_time.elapsed().as_millis() as u64;
            
            if config.verbose {
                log::info!(
                    "Dictionary loaded: {} words in {}ms",
                    word_count, load_time_ms
                );
            }
            
            DictionaryLoadResult::Success {
                trie,
                word_count,
                load_time_ms,
            }
        }
        Ok(Err(e)) => e,
        Err(panic_info) => {
            let message = if let Some(s) = panic_info.downcast_ref::<&str>() {
                s.to_string()
            } else if let Some(s) = panic_info.downcast_ref::<String>() {
                s.clone()
            } else {
                "Unknown panic".to_string()
            };
            
            log::error!("Panic during dictionary parsing: {}", message);
            
            DictionaryLoadResult::PanicError { message }
        }
    }
}

/// Wewnętrzna funkcja parsująca (może panikować).
fn parse_dictionary_internal(
    data: &[u8], 
    config: &DictionaryConfig
) -> Result<(Trie, usize), DictionaryLoadResult> {
    let mut trie = Trie::new();
    let mut word_count = 0_usize;
    let mut line_number = 0_usize;
    
    let cursor = Cursor::new(data);
    
    for line_result in cursor.lines() {
        line_number += 1;
        
        let line = match line_result {
            Ok(l) => l,
            Err(e) => {
                return Err(DictionaryLoadResult::ParseError {
                    message: format!("UTF-8 decode error: {}", e),
                    line_number: Some(line_number),
                });
            }
        };
        
        // Pomiń puste linie i komentarze
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with("//") {
            continue;
        }
        
        // Parsuj w zależności od formatu
        let (word, frequency) = match config.format {
            DictionaryFormat::PlainText => {
                (trimmed.to_string(), 1u32)
            }
            DictionaryFormat::FrequencyTabSeparated => {
                parse_tab_separated(trimmed, line_number)?
            }
            DictionaryFormat::FrequencyCsv => {
                parse_csv_separated(trimmed, line_number)?
            }
        };
        
        // Filtruj po długości
        if word.len() < config.min_word_length || word.len() > config.max_word_length {
            continue;
        }
        
        // Konwertuj do lowercase jeśli skonfigurowane
        let final_word = if config.lowercase {
            word.to_lowercase()
        } else {
            word
        };
        
        // Wstaw do Trie
        trie.insert_with_frequency(&final_word, frequency);
        word_count += 1;
    }
    
    Ok((trie, word_count))
}

/// Parsuje linię w formacie: słowo<TAB>częstość
fn parse_tab_separated(line: &str, line_number: usize) -> Result<(String, u32), DictionaryLoadResult> {
    let parts: Vec<&str> = line.split('\t').collect();
    
    if parts.len() < 2 {
        return Err(DictionaryLoadResult::ParseError {
            message: format!("Expected word<TAB>frequency, got: {}", line),
            line_number: Some(line_number),
        });
    }
    
    let word = parts[0].trim().to_string();
    let frequency: u32 = parts[1].trim().parse().unwrap_or(1);
    
    Ok((word, frequency))
}

/// Parsuje linię w formacie: słowo,częstość
fn parse_csv_separated(line: &str, line_number: usize) -> Result<(String, u32), DictionaryLoadResult> {
    let parts: Vec<&str> = line.split(',').collect();
    
    if parts.len() < 2 {
        return Err(DictionaryLoadResult::ParseError {
            message: format!("Expected word,frequency, got: {}", line),
            line_number: Some(line_number),
        });
    }
    
    let word = parts[0].trim().to_string();
    let frequency: u32 = parts[1].trim().parse().unwrap_or(1);
    
    Ok((word, frequency))
}

/// Szybki parser dla prostego formatu (jedno słowo na linię).
///
/// Zoptymalizowany dla dużych słowników (100k+ słów).
/// Nie używa iteratora linii dla lepszej wydajności.
pub fn parse_plain_text_fast(data: &[u8]) -> DictionaryLoadResult {
    let start_time = std::time::Instant::now();
    
    let result = panic::catch_unwind(AssertUnwindSafe(|| {
        let text = match std::str::from_utf8(data) {
            Ok(t) => t,
            Err(e) => {
                return Err(DictionaryLoadResult::ParseError {
                    message: format!("Invalid UTF-8: {}", e),
                    line_number: None,
                });
            }
        };
        
        let mut trie = Trie::new();
        let mut word_count = 0_usize;
        
        // Split po newline, obsłuż \r\n i \n
        for word in text.split(['\n', '\r']) {
            let trimmed = word.trim();
            if !trimmed.is_empty() && !trimmed.starts_with('#') && !trimmed.starts_with("//") {
                trie.insert(trimmed);
                word_count += 1;
            }
        }
        
        Ok((trie, word_count))
    }));
    
    match result {
        Ok(Ok((trie, word_count))) => {
            DictionaryLoadResult::Success {
                trie,
                word_count,
                load_time_ms: start_time.elapsed().as_millis() as u64,
            }
        }
        Ok(Err(e)) => e,
        Err(panic_info) => {
            let message = panic_info
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| panic_info.downcast_ref::<&str>().map(|s| s.to_string()))
                .unwrap_or_else(|| "Unknown panic".to_string());
            
            DictionaryLoadResult::PanicError { message }
        }
    }
}

/// Globalny słownik (lazy static).
///
/// Używamy tego do przechowywania słownika po stronie Rust,
/// aby uniknąć przekazywania Trie przez JNI.
use std::sync::RwLock;

static GLOBAL_DICTIONARY: RwLock<Option<Trie>> = RwLock::new(None);

/// Ładuje słownik do globalnego stanu.
///
/// Wywoływane z JNI przy starcie aplikacji.
pub fn load_global_dictionary(data: &[u8], format: DictionaryFormat) -> Result<usize, String> {
    let config = DictionaryConfig {
        format,
        verbose: true,
        ..Default::default()
    };
    
    match parse_dictionary(data, &config) {
        DictionaryLoadResult::Success { trie, word_count, load_time_ms } => {
            log::info!("Loaded {} words in {}ms", word_count, load_time_ms);
            
            let mut guard = GLOBAL_DICTIONARY.write().map_err(|e| e.to_string())?;
            *guard = Some(trie);
            
            Ok(word_count)
        }
        DictionaryLoadResult::ParseError { message, line_number } => {
            Err(format!("Parse error at line {:?}: {}", line_number, message))
        }
        DictionaryLoadResult::PanicError { message } => {
            Err(format!("Panic: {}", message))
        }
    }
}

/// Sprawdza czy słowo istnieje w globalnym słowniku.
pub fn dictionary_contains(word: &str) -> bool {
    if let Ok(guard) = GLOBAL_DICTIONARY.read() {
        if let Some(ref trie) = *guard {
            return trie.contains(word);
        }
    }
    false
}

/// Sprawdza czy prefix istnieje w globalnym słowniku.
pub fn dictionary_has_prefix(prefix: &str) -> bool {
    if let Ok(guard) = GLOBAL_DICTIONARY.read() {
        if let Some(ref trie) = *guard {
            return trie.starts_with(prefix);
        }
    }
    false
}

/// Zwraca sugestie dla prefiksu z globalnego słownika.
pub fn dictionary_suggestions(prefix: &str, limit: usize) -> Vec<String> {
    if let Ok(guard) = GLOBAL_DICTIONARY.read() {
        if let Some(ref trie) = *guard {
            return trie.top_words_with_prefix(prefix, limit)
                .into_iter()
                .map(|(word, _)| word)
                .collect();
        }
    }
    Vec::new()
}

// ============================================================================
// TESTY
// ============================================================================
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_plain_text() {
        let data = b"apple\nbanana\ncherry\n";
        
        let result = parse_plain_text_fast(data);
        
        match result {
            DictionaryLoadResult::Success { trie, word_count, .. } => {
                assert_eq!(word_count, 3);
                assert!(trie.contains("apple"));
                assert!(trie.contains("banana"));
                assert!(trie.contains("cherry"));
            }
            _ => panic!("Expected success"),
        }
    }

    #[test]
    fn test_parse_with_comments() {
        let data = b"# This is a comment\napple\n// Another comment\nbanana\n";
        
        let result = parse_plain_text_fast(data);
        
        match result {
            DictionaryLoadResult::Success { trie, word_count, .. } => {
                assert_eq!(word_count, 2);
                assert!(trie.contains("apple"));
                assert!(!trie.contains("# This is a comment"));
            }
            _ => panic!("Expected success"),
        }
    }

    #[test]
    fn test_parse_tab_separated() {
        let data = b"the\t1000000\nbe\t500000\nand\t450000\n";
        
        let config = DictionaryConfig {
            format: DictionaryFormat::FrequencyTabSeparated,
            ..Default::default()
        };
        
        let result = parse_dictionary(data, &config);
        
        match result {
            DictionaryLoadResult::Success { trie, word_count, .. } => {
                assert_eq!(word_count, 3);
                assert!(trie.contains("the"));
                
                // Sprawdź że "the" ma najwyższą częstość
                let top = trie.top_words_with_prefix("", 1);
                assert_eq!(top[0].0, "the");
            }
            _ => panic!("Expected success"),
        }
    }

    #[test]
    fn test_parse_csv() {
        let data = b"hello,100\nworld,50\n";
        
        let config = DictionaryConfig {
            format: DictionaryFormat::FrequencyCsv,
            ..Default::default()
        };
        
        let result = parse_dictionary(data, &config);
        
        match result {
            DictionaryLoadResult::Success { word_count, .. } => {
                assert_eq!(word_count, 2);
            }
            _ => panic!("Expected success"),
        }
    }

    #[test]
    fn test_min_max_word_length() {
        let data = b"a\nab\nabc\nabcd\nabcde\nabcdef\n";
        
        let config = DictionaryConfig {
            min_word_length: 3,
            max_word_length: 5,
            ..Default::default()
        };
        
        let result = parse_dictionary(data, &config);
        
        match result {
            DictionaryLoadResult::Success { trie, word_count, .. } => {
                assert_eq!(word_count, 3); // abc, abcd, abcde
                assert!(!trie.contains("a"));
                assert!(!trie.contains("ab"));
                assert!(trie.contains("abc"));
                assert!(trie.contains("abcd"));
                assert!(trie.contains("abcde"));
                assert!(!trie.contains("abcdef"));
            }
            _ => panic!("Expected success"),
        }
    }

    #[test]
    fn test_global_dictionary() {
        // Ten test modyfikuje globalny stan - sprawdzamy tylko że load działa
        let data = b"uniquetestword123\nuniquetestword456\n";
        
        let result = load_global_dictionary(data, DictionaryFormat::PlainText);
        assert!(result.is_ok(), "load_global_dictionary should succeed");
        
        // Sprawdź że nasze unikalne słowa są w słowniku
        // (używamy unikalnych prefiksów aby nie kolidować z innymi testami)
        assert!(dictionary_contains("uniquetestword123"));
        assert!(dictionary_has_prefix("uniquetest"));
    }

    #[test]
    fn test_invalid_utf8() {
        let data = b"valid\n\xff\xfe invalid\n";
        
        let result = parse_plain_text_fast(data);
        
        match result {
            DictionaryLoadResult::ParseError { message, .. } => {
                assert!(message.contains("UTF-8"));
            }
            _ => panic!("Expected parse error"),
        }
    }
}
