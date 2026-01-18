// ============================================================================
// trie.rs - Drzewo prefiksowe (Trie) dla ultra-szybkiego wyszukiwania słów
// ============================================================================
//
// Trie (wymawiane "try") to struktura danych zoptymalizowana pod wyszukiwanie
// prefiksów. Jest kluczowa dla autokorekty i sugestii słów w klawiaturze.
//
// ============================================================================

/// ============================================================================
/// # Złożoność Obliczeniowa: Trie vs HashMap vs BinarySearch
/// ============================================================================
///
/// ## Problem: Wyszukiwanie prefiksów
///
/// Mamy słownik 100,000 słów. Użytkownik wpisał "pro" i chcemy znaleźć
/// wszystkie słowa zaczynające się od "pro".
///
/// ## Porównanie struktur danych
///
/// | Operacja | Trie | HashMap | Posortowana lista |
/// |----------|------|---------|-------------------|
/// | Sprawdź prefix | O(L) | O(N) ❌ | O(log N + M) |
/// | Znajdź słowo | O(L) | O(L) avg | O(log N) |
/// | Wstaw słowo | O(L) | O(L) avg | O(N) ❌ |
/// | Pamięć | O(A×N×L) | O(N×L) | O(N×L) |
///
/// Gdzie:
/// - L = długość słowa/prefiksu
/// - N = liczba słów w słowniku
/// - M = liczba wyników
/// - A = rozmiar alfabetu (26 dla a-z)
///
/// ## Dlaczego Trie jest lepsze od HashMap dla autokorekty?
///
/// ### 1. Wyszukiwanie prefiksów
///
/// **HashMap:**
/// ```text
/// HashMap: {"programming", "program", "progress", "problem", ...}
///
/// Szukaj prefix "pro":
/// - Iteruj przez WSZYSTKIE klucze
/// - Sprawdź czy key.starts_with("pro")
/// - ❌ O(N) - musimy sprawdzić każde słowo!
/// ```
///
/// **Trie:**
/// ```text
///           root
///            │
///            p
///            │
///            r
///            │
///            o ← dotarliśmy w O(3) krokach!
///           /│\
///          g b ...(dzieci = słowa z prefiksem "pro")
/// ```
/// - ✅ O(L) - tylko 3 kroki dla "pro"
///
/// ### 2. Inkrementalne dopasowanie (key for swipe typing)
///
/// Użytkownik przesuwa palcem: p → pr → pro → prog
///
/// **HashMap**: Każda litera = pełne O(N) skanowanie
/// **Trie**: Każda litera = 1 krok w dół, reużywamy poprzedni stan!
///
/// ### 3. Fuzzy matching (podobne słowa)
///
/// Trie pozwala na DFS z tolerancją błędów (edit distance).
/// HashMap wymaga porównania z każdym słowem.
///
/// ## Kiedy HashMap jest lepsze?
///
/// - Tylko dokładne dopasowania (spell check: "czy słowo istnieje?")
/// - Mała liczba słów
/// - Brak operacji prefiksowych
///
/// ## Wizualizacja struktury Trie
///
/// ```text
/// Słowa: ["cat", "car", "card", "care", "dog"]
///
///              (root)
///              /    \
///             c      d
///             |      |
///             a      o
///            /|\     |
///           t r d    g*
///           * |*\
///             e  d*
///             *
///
/// * = koniec słowa (is_word = true)
/// ```
///
// ============================================================================

use std::collections::HashMap;

/// Węzeł drzewa Trie.
///
/// Używamy HashMap zamiast tablicy [Option<Box<TrieNode>>; 26] dla:
/// - Oszczędności pamięci (nie alokujemy pustych dzieci)
/// - Obsługi znaków spoza a-z (polskie, emotikony)
#[derive(Debug, Default)]
pub struct TrieNode {
    /// Dzieci węzła: litera → węzeł potomny
    children: HashMap<char, Box<TrieNode>>,
    
    /// Czy ten węzeł kończy poprawne słowo?
    is_word: bool,
    
    /// Częstość słowa (dla rankingu sugestii)
    /// Wyższa = częściej używane
    frequency: u32,
}

impl TrieNode {
    /// Tworzy nowy pusty węzeł.
    #[inline]
    pub fn new() -> Self {
        Self::default()
    }
    
    /// Czy węzeł jest liściem (brak dzieci)?
    #[inline]
    pub fn is_leaf(&self) -> bool {
        self.children.is_empty()
    }
    
    /// Liczba dzieci.
    #[inline]
    pub fn child_count(&self) -> usize {
        self.children.len()
    }
}

/// Drzewo prefiksowe (Trie) dla szybkiego wyszukiwania słów.
///
/// # Złożoność czasowa
///
/// | Operacja | Złożoność |
/// |----------|-----------|
/// | `insert` | O(L) |
/// | `contains` | O(L) |
/// | `starts_with` | O(L) |
/// | `words_with_prefix` | O(L + M) |
///
/// Gdzie L = długość słowa, M = liczba wyników.
///
/// # Przykład
///
/// ```rust
/// let mut trie = Trie::new();
///
/// trie.insert("program");
/// trie.insert("programming");
/// trie.insert("progress");
///
/// assert!(trie.starts_with("pro"));
/// assert!(trie.contains("program"));
/// assert!(!trie.contains("prog"));
///
/// let suggestions = trie.words_with_prefix("pro");
/// // ["program", "programming", "progress"]
/// ```
#[derive(Debug, Default)]
pub struct Trie {
    /// Korzeń drzewa
    root: TrieNode,
    
    /// Liczba słów w drzewie
    word_count: usize,
}

impl Trie {
    /// Tworzy nowe puste drzewo Trie.
    pub fn new() -> Self {
        Self::default()
    }
    
    /// Wstawia słowo do drzewa.
    ///
    /// # Złożoność: O(L)
    ///
    /// Gdzie L = długość słowa.
    ///
    /// # Algorytm
    ///
    /// ```text
    /// 1. Zacznij od korzenia
    /// 2. Dla każdej litery słowa:
    ///    a. Jeśli dziecko z tą literą nie istnieje → utwórz
    ///    b. Przejdź do dziecka
    /// 3. Oznacz ostatni węzeł jako koniec słowa
    /// ```
    pub fn insert(&mut self, word: &str) {
        self.insert_with_frequency(word, 1);
    }
    
    /// Wstawia słowo z określoną częstością.
    pub fn insert_with_frequency(&mut self, word: &str, frequency: u32) {
        let mut current = &mut self.root;
        
        for ch in word.chars() {
            // Lowercase dla case-insensitive matching
            let ch_lower = ch.to_ascii_lowercase();
            
            // Utwórz węzeł jeśli nie istnieje, przejdź do niego
            current = current.children
                .entry(ch_lower)
                .or_insert_with(|| Box::new(TrieNode::new()));
        }
        
        // Oznacz jako koniec słowa
        if !current.is_word {
            self.word_count += 1;
        }
        current.is_word = true;
        current.frequency = current.frequency.saturating_add(frequency);
    }
    
    /// Sprawdza czy słowo istnieje w drzewie.
    ///
    /// # Złożoność: O(L)
    ///
    /// # Różnica od `starts_with`
    ///
    /// - `contains("pro")` → false (jeśli "pro" nie jest słowem)
    /// - `starts_with("pro")` → true (jeśli istnieją słowa z prefiksem)
    pub fn contains(&self, word: &str) -> bool {
        self.find_node(word)
            .map(|node| node.is_word)
            .unwrap_or(false)
    }
    
    /// Sprawdza czy istnieje słowo z danym prefiksem.
    ///
    /// # Złożoność: O(L)
    ///
    /// Gdzie L = długość prefiksu.
    ///
    /// # Przykład
    ///
    /// ```rust
    /// trie.insert("programming");
    /// assert!(trie.starts_with("pro")); // true
    /// assert!(!trie.starts_with("xyz")); // false
    /// ```
    pub fn starts_with(&self, prefix: &str) -> bool {
        self.find_node(prefix).is_some()
    }
    
    /// Znajduje węzeł dla danego prefiksu.
    ///
    /// # Złożoność: O(L)
    fn find_node(&self, prefix: &str) -> Option<&TrieNode> {
        let mut current = &self.root;
        
        for ch in prefix.chars() {
            let ch_lower = ch.to_ascii_lowercase();
            match current.children.get(&ch_lower) {
                Some(child) => current = child,
                None => return None,
            }
        }
        
        Some(current)
    }
    
    /// Zwraca wszystkie słowa z danym prefiksem.
    ///
    /// # Złożoność: O(L + M)
    ///
    /// Gdzie L = długość prefiksu, M = liczba wyników.
    ///
    /// # Algorytm
    ///
    /// ```text
    /// 1. Znajdź węzeł prefiksu: O(L)
    /// 2. DFS po poddrzewie, zbierając słowa: O(M)
    /// ```
    pub fn words_with_prefix(&self, prefix: &str) -> Vec<String> {
        let mut results = Vec::new();
        
        if let Some(node) = self.find_node(prefix) {
            let mut current_word = prefix.to_string();
            self.collect_words(node, &mut current_word, &mut results);
        }
        
        results
    }
    
    /// Zwraca top N słów z prefiksem, posortowane po częstości.
    ///
    /// # Złożoność: O(L + M log M)
    pub fn top_words_with_prefix(&self, prefix: &str, limit: usize) -> Vec<(String, u32)> {
        let mut results = Vec::new();
        
        if let Some(node) = self.find_node(prefix) {
            let mut current_word = prefix.to_string();
            self.collect_words_with_freq(node, &mut current_word, &mut results);
        }
        
        // Sortuj malejąco po częstości
        results.sort_by(|a, b| b.1.cmp(&a.1));
        results.truncate(limit);
        
        results
    }
    
    /// Helper: Zbiera słowa przez DFS.
    fn collect_words(&self, node: &TrieNode, current: &mut String, results: &mut Vec<String>) {
        if node.is_word {
            results.push(current.clone());
        }
        
        for (&ch, child) in &node.children {
            current.push(ch);
            self.collect_words(child, current, results);
            current.pop();
        }
    }
    
    /// Helper: Zbiera słowa z częstością.
    fn collect_words_with_freq(
        &self, 
        node: &TrieNode, 
        current: &mut String, 
        results: &mut Vec<(String, u32)>
    ) {
        if node.is_word {
            results.push((current.clone(), node.frequency));
        }
        
        for (&ch, child) in &node.children {
            current.push(ch);
            self.collect_words_with_freq(child, current, results);
            current.pop();
        }
    }
    
    /// Liczba słów w drzewie.
    #[inline]
    pub fn word_count(&self) -> usize {
        self.word_count
    }
    
    /// Czy drzewo jest puste?
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.word_count == 0
    }
    
    /// Usuwa słowo z drzewa.
    ///
    /// # Złożoność: O(L)
    ///
    /// Uwaga: Nie usuwa węzłów, tylko odznacza is_word.
    /// Dla pełnego usuwania węzłów użyj `remove_full`.
    pub fn remove(&mut self, word: &str) -> bool {
        let mut current = &mut self.root;
        
        for ch in word.chars() {
            let ch_lower = ch.to_ascii_lowercase();
            match current.children.get_mut(&ch_lower) {
                Some(child) => current = child,
                None => return false,
            }
        }
        
        if current.is_word {
            current.is_word = false;
            self.word_count -= 1;
            true
        } else {
            false
        }
    }
    
    /// Buduje Trie z iteratora słów.
    pub fn from_words<I, S>(words: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut trie = Trie::new();
        for word in words {
            trie.insert(word.as_ref());
        }
        trie
    }
    
    /// Zwraca liczbę sugestii dla prefiksu (szybkie, bez alokacji).
    ///
    /// Przydatne do sprawdzenia czy warto pokazywać dropdown.
    pub fn count_words_with_prefix(&self, prefix: &str) -> usize {
        if let Some(node) = self.find_node(prefix) {
            self.count_words_in_subtree(node)
        } else {
            0
        }
    }
    
    fn count_words_in_subtree(&self, node: &TrieNode) -> usize {
        let mut count = if node.is_word { 1 } else { 0 };
        for child in node.children.values() {
            count += self.count_words_in_subtree(child);
        }
        count
    }
}

/// Compact Trie Node używający tablicy zamiast HashMap.
///
/// Dla samych liter a-z, tablica jest szybsza (brak hashowania).
/// Zajmuje więcej pamięci ale ma lepszą cache locality.
#[derive(Debug)]
#[derive(Default)]
pub struct ArrayTrieNode {
    /// Dzieci: indeks 0-25 = 'a'-'z'
    children: [Option<Box<ArrayTrieNode>>; 26],
    is_word: bool,
    frequency: u32,
}


impl ArrayTrieNode {
    #[inline]
    fn char_to_index(ch: char) -> Option<usize> {
        let ch_lower = ch.to_ascii_lowercase();
        if ch_lower.is_ascii_lowercase() {
            Some((ch_lower as usize) - ('a' as usize))
        } else {
            None
        }
    }
    
    #[inline]
    fn index_to_char(idx: usize) -> char {
        (b'a' + idx as u8) as char
    }
}

/// Szybka wersja Trie używająca tablicy dla a-z.
///
/// # Kiedy używać?
///
/// - Słownik zawiera tylko litery a-z (bez polskich znaków)
/// - Wydajność jest krytyczna
/// - Pamięć nie jest ograniczeniem
#[derive(Debug, Default)]
pub struct ArrayTrie {
    root: ArrayTrieNode,
    word_count: usize,
}

impl ArrayTrie {
    pub fn new() -> Self {
        Self::default()
    }
    
    /// Wstawia słowo (tylko a-z).
    ///
    /// # Złożoność: O(L)
    pub fn insert(&mut self, word: &str) -> bool {
        let mut current = &mut self.root;
        
        for ch in word.chars() {
            let idx = match ArrayTrieNode::char_to_index(ch) {
                Some(i) => i,
                None => return false, // Nieobsługiwany znak
            };
            
            if current.children[idx].is_none() {
                current.children[idx] = Some(Box::new(ArrayTrieNode::default()));
            }
            current = current.children[idx].as_mut().unwrap();
        }
        
        if !current.is_word {
            self.word_count += 1;
            current.is_word = true;
        }
        current.frequency = current.frequency.saturating_add(1);
        true
    }
    
    /// Sprawdza czy słowo istnieje.
    ///
    /// # Złożoność: O(L)
    pub fn contains(&self, word: &str) -> bool {
        let mut current = &self.root;
        
        for ch in word.chars() {
            let idx = match ArrayTrieNode::char_to_index(ch) {
                Some(i) => i,
                None => return false,
            };
            
            match &current.children[idx] {
                Some(child) => current = child,
                None => return false,
            }
        }
        
        current.is_word
    }
    
    /// Sprawdza czy prefix istnieje.
    ///
    /// # Złożoność: O(L)
    pub fn starts_with(&self, prefix: &str) -> bool {
        let mut current = &self.root;
        
        for ch in prefix.chars() {
            let idx = match ArrayTrieNode::char_to_index(ch) {
                Some(i) => i,
                None => return false,
            };
            
            match &current.children[idx] {
                Some(child) => current = child,
                None => return false,
            }
        }
        
        true
    }
    
    #[inline]
    pub fn word_count(&self) -> usize {
        self.word_count
    }
}

// ============================================================================
// TESTY
// ============================================================================
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_trie_insert_and_contains() {
        let mut trie = Trie::new();
        
        trie.insert("hello");
        trie.insert("world");
        trie.insert("help");
        
        assert!(trie.contains("hello"));
        assert!(trie.contains("world"));
        assert!(trie.contains("help"));
        assert!(!trie.contains("hell")); // Prefix, ale nie słowo
        assert!(!trie.contains("helping")); // Nie dodane
    }

    #[test]
    fn test_trie_starts_with() {
        let mut trie = Trie::new();
        
        trie.insert("programming");
        trie.insert("program");
        trie.insert("progress");
        
        assert!(trie.starts_with("pro"));
        assert!(trie.starts_with("prog"));
        assert!(trie.starts_with("progra"));
        assert!(!trie.starts_with("xyz"));
        assert!(!trie.starts_with("programx"));
    }

    #[test]
    fn test_trie_words_with_prefix() {
        let mut trie = Trie::new();
        
        trie.insert("car");
        trie.insert("card");
        trie.insert("care");
        trie.insert("careful");
        trie.insert("dog");
        
        let suggestions = trie.words_with_prefix("car");
        
        assert_eq!(suggestions.len(), 4);
        assert!(suggestions.contains(&"car".to_string()));
        assert!(suggestions.contains(&"card".to_string()));
        assert!(suggestions.contains(&"care".to_string()));
        assert!(suggestions.contains(&"careful".to_string()));
        assert!(!suggestions.contains(&"dog".to_string()));
    }

    #[test]
    fn test_trie_case_insensitive() {
        let mut trie = Trie::new();
        
        trie.insert("Hello");
        
        assert!(trie.contains("hello"));
        assert!(trie.contains("Hello"));
        assert!(trie.contains("HELLO"));
    }

    #[test]
    fn test_trie_word_count() {
        let mut trie = Trie::new();
        
        assert_eq!(trie.word_count(), 0);
        
        trie.insert("one");
        trie.insert("two");
        trie.insert("three");
        
        assert_eq!(trie.word_count(), 3);
        
        // Duplikat
        trie.insert("one");
        assert_eq!(trie.word_count(), 3);
    }

    #[test]
    fn test_trie_remove() {
        let mut trie = Trie::new();
        
        trie.insert("hello");
        trie.insert("help");
        
        assert!(trie.contains("hello"));
        assert!(trie.remove("hello"));
        assert!(!trie.contains("hello"));
        assert!(trie.contains("help")); // Inne słowo nadal istnieje
        
        assert!(!trie.remove("nonexistent"));
    }

    #[test]
    fn test_trie_from_words() {
        let words = vec!["apple", "banana", "cherry"];
        let trie = Trie::from_words(words);
        
        assert_eq!(trie.word_count(), 3);
        assert!(trie.contains("apple"));
        assert!(trie.contains("banana"));
    }

    #[test]
    fn test_trie_top_words() {
        let mut trie = Trie::new();
        
        trie.insert_with_frequency("the", 1000);
        trie.insert_with_frequency("there", 50);
        trie.insert_with_frequency("then", 200);
        trie.insert_with_frequency("them", 100);
        
        let top = trie.top_words_with_prefix("the", 2);
        
        assert_eq!(top.len(), 2);
        assert_eq!(top[0].0, "the");
        assert_eq!(top[0].1, 1000);
        assert_eq!(top[1].0, "then");
        assert_eq!(top[1].1, 200);
    }

    #[test]
    fn test_array_trie_basic() {
        let mut trie = ArrayTrie::new();
        
        assert!(trie.insert("hello"));
        assert!(trie.insert("help"));
        
        assert!(trie.contains("hello"));
        assert!(trie.starts_with("hel"));
        assert!(!trie.contains("hel"));
    }

    #[test]
    fn test_array_trie_invalid_chars() {
        let mut trie = ArrayTrie::new();
        
        assert!(!trie.insert("hello123")); // Cyfry nie obsługiwane
        assert!(!trie.contains("hello123"));
    }

    #[test]
    fn test_count_words_with_prefix() {
        let mut trie = Trie::new();
        
        trie.insert("programming");
        trie.insert("program");
        trie.insert("progress");
        trie.insert("project");
        trie.insert("dog");
        
        assert_eq!(trie.count_words_with_prefix("pro"), 4);
        assert_eq!(trie.count_words_with_prefix("prog"), 3);
        assert_eq!(trie.count_words_with_prefix("program"), 2);
        assert_eq!(trie.count_words_with_prefix("xyz"), 0);
    }
}
