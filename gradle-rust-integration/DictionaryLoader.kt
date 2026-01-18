// ============================================================================
// DictionaryLoader.kt - Ładowanie słownika z assets i wysyłanie do Rust
// ============================================================================
//
// Ten plik zawiera kod Kotlin do:
// 1. Czytania skompresowanego słownika z assets
// 2. Dekompresji (gzip)
// 3. Przesyłania do Rust przez JNI
//
// UŻYCIE:
//   DictionaryLoader.loadFromAssets(context, "dictionary.txt.gz")
//
// ============================================================================

package org.florisboard.libnative

import android.content.Context
import android.util.Log
import java.io.ByteArrayOutputStream
import java.io.IOException
import java.io.InputStream
import java.util.zip.GZIPInputStream

/**
 * Loader słownika z obsługą kompresji i transferem do Rust.
 *
 * ## Wspierane formaty plików:
 * - `.txt` — plain text (jedno słowo na linię)
 * - `.txt.gz` — skompresowany gzip
 * - `.tsv` — słowo + częstość rozdzielone tabulatorem
 *
 * ## Przykład użycia:
 * ```kotlin
 * class MyIMEService : InputMethodService() {
 *     override fun onCreate() {
 *         super.onCreate()
 *         
 *         // Załaduj słownik w tle
 *         lifecycleScope.launch(Dispatchers.IO) {
 *             val result = DictionaryLoader.loadFromAssets(
 *                 context = this@MyIMEService,
 *                 assetPath = "dictionaries/en_US.txt.gz"
 *             )
 *             
 *             when (result) {
 *                 is DictionaryLoadResult.Success -> {
 *                     Log.i("Dict", "Loaded ${result.wordCount} words in ${result.loadTimeMs}ms")
 *                 }
 *                 is DictionaryLoadResult.Error -> {
 *                     Log.e("Dict", "Failed: ${result.message}")
 *                 }
 *             }
 *         }
 *     }
 * }
 * ```
 */
object DictionaryLoader {
    
    private const val TAG = "DictionaryLoader"
    
    /**
     * Format słownika.
     */
    enum class Format {
        /** Jedno słowo na linię */
        PLAIN_TEXT,
        /** słowo<TAB>częstość */
        FREQUENCY_TAB,
        /** słowo,częstość */
        FREQUENCY_CSV
    }
    
    /**
     * Wynik ładowania słownika.
     */
    sealed class DictionaryLoadResult {
        data class Success(
            val wordCount: Int,
            val loadTimeMs: Long
        ) : DictionaryLoadResult()
        
        data class Error(
            val message: String,
            val exception: Throwable? = null
        ) : DictionaryLoadResult()
    }
    
    /**
     * Ładuje słownik z assets i przesyła do Rust.
     *
     * @param context Android Context
     * @param assetPath Ścieżka w assets (np. "dictionaries/en.txt.gz")
     * @param format Format pliku
     * @return Wynik ładowania
     */
    fun loadFromAssets(
        context: Context,
        assetPath: String,
        format: Format = Format.PLAIN_TEXT
    ): DictionaryLoadResult {
        val startTime = System.currentTimeMillis()
        
        return try {
            // Krok 1: Czytaj plik z assets
            Log.d(TAG, "Loading dictionary from: $assetPath")
            
            val inputStream = context.assets.open(assetPath)
            
            // Krok 2: Dekompresuj jeśli gzip
            val dataStream: InputStream = if (assetPath.endsWith(".gz")) {
                Log.d(TAG, "Decompressing gzip...")
                GZIPInputStream(inputStream)
            } else {
                inputStream
            }
            
            // Krok 3: Czytaj wszystkie bajty
            val bytes = readAllBytes(dataStream)
            dataStream.close()
            
            Log.d(TAG, "Read ${bytes.size} bytes, sending to Rust...")
            
            // Krok 4: Wyślij do Rust
            val formatCode = when (format) {
                Format.PLAIN_TEXT -> 0
                Format.FREQUENCY_TAB -> 1
                Format.FREQUENCY_CSV -> 2
            }
            
            val wordCount = NativeDictionary.loadDictionary(bytes, formatCode)
            
            if (wordCount < 0) {
                return DictionaryLoadResult.Error(
                    message = "Rust returned error code: $wordCount"
                )
            }
            
            val loadTimeMs = System.currentTimeMillis() - startTime
            Log.i(TAG, "Dictionary loaded: $wordCount words in ${loadTimeMs}ms")
            
            DictionaryLoadResult.Success(
                wordCount = wordCount,
                loadTimeMs = loadTimeMs
            )
            
        } catch (e: IOException) {
            Log.e(TAG, "IO error loading dictionary", e)
            DictionaryLoadResult.Error(
                message = "Failed to read asset: ${e.message}",
                exception = e
            )
        } catch (e: Exception) {
            Log.e(TAG, "Error loading dictionary", e)
            DictionaryLoadResult.Error(
                message = "Unexpected error: ${e.message}",
                exception = e
            )
        }
    }
    
    /**
     * Ładuje słownik ze stringa (dla testów lub małych słowników).
     */
    fun loadFromString(data: String, format: Format = Format.PLAIN_TEXT): DictionaryLoadResult {
        val bytes = data.toByteArray(Charsets.UTF_8)
        val formatCode = when (format) {
            Format.PLAIN_TEXT -> 0
            Format.FREQUENCY_TAB -> 1
            Format.FREQUENCY_CSV -> 2
        }
        
        return try {
            val wordCount = NativeDictionary.loadDictionary(bytes, formatCode)
            
            if (wordCount < 0) {
                DictionaryLoadResult.Error("Rust error: $wordCount")
            } else {
                DictionaryLoadResult.Success(wordCount, 0)
            }
        } catch (e: Exception) {
            DictionaryLoadResult.Error(e.message ?: "Unknown error", e)
        }
    }
    
    /**
     * Sprawdza czy słowo istnieje w słowniku.
     */
    fun contains(word: String): Boolean {
        return NativeDictionary.contains(word)
    }
    
    /**
     * Sprawdza czy istnieje słowo z danym prefiksem.
     */
    fun hasPrefix(prefix: String): Boolean {
        return NativeDictionary.hasPrefix(prefix)
    }
    
    /**
     * Zwraca sugestie dla prefiksu.
     *
     * @param prefix Prefix do wyszukania
     * @param limit Maksymalna liczba wyników
     * @return Lista słów posortowana po częstości
     */
    fun getSuggestions(prefix: String, limit: Int = 10): List<String> {
        return NativeDictionary.getSuggestions(prefix, limit).toList()
    }
    
    /**
     * Czyta wszystkie bajty ze strumienia.
     * 
     * Alternatywa dla InputStream.readAllBytes() która jest dostępna od API 33.
     */
    private fun readAllBytes(input: InputStream): ByteArray {
        val buffer = ByteArrayOutputStream()
        val chunk = ByteArray(8192)
        var bytesRead: Int
        
        while (input.read(chunk).also { bytesRead = it } != -1) {
            buffer.write(chunk, 0, bytesRead)
        }
        
        return buffer.toByteArray()
    }
}

/**
 * Native bindings dla operacji słownikowych.
 *
 * Te funkcje są zaimplementowane w Rust (dictionary.rs + jni_dictionary.rs).
 */
object NativeDictionary {
    
    init {
        // Ładuj bibliotekę natywną
        System.loadLibrary("fl_native")
    }
    
    /**
     * Ładuje słownik z tablicy bajtów.
     *
     * @param data Surowe bajty słownika (UTF-8)
     * @param format Format: 0=PlainText, 1=FrequencyTab, 2=FrequencyCsv
     * @return Liczba załadowanych słów lub kod błędu (<0)
     */
    @JvmStatic
    external fun loadDictionary(data: ByteArray, format: Int): Int
    
    /**
     * Sprawdza czy słowo istnieje.
     */
    @JvmStatic
    external fun contains(word: String): Boolean
    
    /**
     * Sprawdza czy prefix istnieje.
     */
    @JvmStatic
    external fun hasPrefix(prefix: String): Boolean
    
    /**
     * Zwraca sugestie dla prefiksu.
     */
    @JvmStatic
    external fun getSuggestions(prefix: String, limit: Int): Array<String>
}
