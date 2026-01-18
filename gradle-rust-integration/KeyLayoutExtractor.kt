/*
 * ============================================================================
 * KeyLayoutExtractor.kt - Ekstrakcja pozycji klawiszy z FlorisBoard
 * ============================================================================
 *
 * Ta klasa pobiera współrzędne środków klawiszy z obecnego układu klawiatury
 * FlorisBoard i przesyła je do Rust przez JNI dla algorytmu DTW.
 *
 * LOKALIZACJA W PROJEKCIE:
 * lib/native/src/main/kotlin/org/florisboard/libnative/KeyLayoutExtractor.kt
 *
 * ============================================================================
 */

package org.florisboard.libnative

import android.util.Log
import android.view.View

/**
 * Interfejs JNI dla modułu NativeKeyLayout w Rust.
 *
 * Definiuje funkcje do przesyłania mapy klawiszy i sprawdzania stanu.
 */
object NativeKeyLayout {
    /**
     * Ustawia mapę pozycji klawiszy w Rust.
     *
     * @param keys String z literami klawiszy (np. "qwertyuiopasdfghjklzxcvbnm")
     * @param xPositions FloatArray z pozycjami X środków klawiszy
     * @param yPositions FloatArray z pozycjami Y środków klawiszy
     * @param keyboardWidth Szerokość klawiatury w pikselach
     * @param keyboardHeight Wysokość klawiatury w pikselach
     * @return true jeśli ustawienie się powiodło
     */
    external fun setKeyLayout(
        keys: String,
        xPositions: FloatArray,
        yPositions: FloatArray,
        keyboardWidth: Float,
        keyboardHeight: Float
    ): Boolean
    
    /**
     * Sprawdza czy layout został zainicjalizowany.
     */
    external fun isLayoutInitialized(): Boolean
    
    /**
     * Pobiera liczbę klawiszy w layoutcie.
     */
    external fun getKeyCount(): Int
}

/**
 * Dane klawisza: litera i jej pozycja.
 */
data class KeyData(
    val char: Char,
    val centerX: Float,
    val centerY: Float
)

/**
 * Ekstractor pozycji klawiszy z layoutu klawiatury.
 *
 * ## Użycie
 *
 * ```kotlin
 * // W TextKeyboardLayoutController lub podobnym:
 * val extractor = KeyLayoutExtractor()
 * 
 * // Po renderowaniu layoutu:
 * val success = extractor.extractAndSendToRust(keyboardView)
 * 
 * // Lub z gotowymi danymi:
 * extractor.sendToRust(keyDataList, width, height)
 * ```
 */
class KeyLayoutExtractor {
    
    companion object {
        private const val TAG = "KeyLayoutExtractor"
        
        /**
         * Standardowy układ QWERTY.
         *
         * Używany jako fallback gdy nie można pobrać layoutu z View.
         */
        val QWERTY_LAYOUT = listOf(
            // Rząd 1
            listOf('q', 'w', 'e', 'r', 't', 'y', 'u', 'i', 'o', 'p'),
            // Rząd 2
            listOf('a', 's', 'd', 'f', 'g', 'h', 'j', 'k', 'l'),
            // Rząd 3
            listOf('z', 'x', 'c', 'v', 'b', 'n', 'm')
        )
    }
    
    /**
     * Generuje mapę klawiszy dla standardowego QWERTY.
     *
     * Oblicza pozycje na podstawie wymiarów klawiatury.
     *
     * @param keyboardWidth Szerokość klawiatury w pikselach
     * @param keyboardHeight Wysokość klawiatury w pikselach (tylko dla liter)
     * @param topPadding Padding od góry (np. dla paska sugestii)
     * @return Lista KeyData z pozycjami środków klawiszy
     */
    fun generateQwertyLayout(
        keyboardWidth: Float,
        keyboardHeight: Float,
        topPadding: Float = 0f
    ): List<KeyData> {
        val keys = mutableListOf<KeyData>()
        
        val rowCount = QWERTY_LAYOUT.size
        val rowHeight = keyboardHeight / rowCount
        
        for ((rowIndex, row) in QWERTY_LAYOUT.withIndex()) {
            val keyCount = row.size
            val keyWidth = keyboardWidth / 10f // Normalizuj do 10 klawiszy szerokości
            
            // Przesunięcie rzędu (QWERTY offset)
            val rowOffset = when (rowIndex) {
                0 -> 0f           // Pierwszy rząd bez offsetu
                1 -> keyWidth * 0.5f  // Drugi rząd: półklawisz
                2 -> keyWidth * 1.5f  // Trzeci rząd: 1.5 klawisza
                else -> 0f
            }
            
            for ((keyIndex, keyChar) in row.withIndex()) {
                val centerX = rowOffset + (keyIndex + 0.5f) * keyWidth
                val centerY = topPadding + (rowIndex + 0.5f) * rowHeight
                
                keys.add(KeyData(keyChar, centerX, centerY))
            }
        }
        
        Log.d(TAG, "Generated QWERTY layout: ${keys.size} keys, ${keyboardWidth}x${keyboardHeight}")
        return keys
    }
    
    /**
     * Wysyła layout do Rust przez JNI.
     *
     * @param keys Lista danych klawiszy
     * @param keyboardWidth Szerokość klawiatury
     * @param keyboardHeight Wysokość klawiatury
     * @return true jeśli transfer się powiódł
     */
    fun sendToRust(
        keys: List<KeyData>,
        keyboardWidth: Float,
        keyboardHeight: Float
    ): Boolean {
        if (keys.isEmpty()) {
            Log.w(TAG, "Empty key list, not sending to Rust")
            return false
        }
        
        // Konwertuj do formatów oczekiwanych przez JNI
        val keysString = keys.map { it.char }.joinToString("")
        val xPositions = keys.map { it.centerX }.toFloatArray()
        val yPositions = keys.map { it.centerY }.toFloatArray()
        
        Log.d(TAG, "Sending ${keys.size} keys to Rust: $keysString")
        Log.d(TAG, "Keyboard dimensions: ${keyboardWidth}x${keyboardHeight}")
        
        return try {
            val success = NativeKeyLayout.setKeyLayout(
                keysString,
                xPositions,
                yPositions,
                keyboardWidth,
                keyboardHeight
            )
            
            if (success) {
                Log.i(TAG, "✅ Key layout sent to Rust successfully")
            } else {
                Log.e(TAG, "❌ Failed to send key layout to Rust")
            }
            
            success
        } catch (e: UnsatisfiedLinkError) {
            Log.e(TAG, "Native library not loaded", e)
            false
        } catch (e: Exception) {
            Log.e(TAG, "Error sending key layout", e)
            false
        }
    }
    
    /**
     * Ekstrakt layout z View i wyślij do Rust.
     *
     * Używaj tej metody gdy masz dostęp do wyrenderowanego KeyboardView.
     *
     * @param keyboardView View klawiatury
     * @return true jeśli ekstrakcja i transfer się powiodły
     */
    fun extractAndSendFromView(keyboardView: View): Boolean {
        val width = keyboardView.width.toFloat()
        val height = keyboardView.height.toFloat()
        
        if (width <= 0 || height <= 0) {
            Log.w(TAG, "Keyboard view has invalid dimensions: ${width}x${height}")
            return false
        }
        
        // Generuj layout QWERTY (uproszczone - w pełnej implementacji
        // należy iterować po child Views i pobierać rzeczywiste pozycje)
        val keys = generateQwertyLayout(width, height)
        
        return sendToRust(keys, width, height)
    }
    
    /**
     * Wyślij fallback QWERTY layout dla podanych wymiarów.
     *
     * Użyj gdy nie masz dostępu do rzeczywistego View.
     */
    fun sendFallbackLayout(
        keyboardWidth: Float = 1080f,
        keyboardHeight: Float = 800f
    ): Boolean {
        Log.d(TAG, "Using fallback QWERTY layout")
        val keys = generateQwertyLayout(keyboardWidth, keyboardHeight)
        return sendToRust(keys, keyboardWidth, keyboardHeight)
    }
    
    /**
     * Sprawdza status layoutu w Rust.
     */
    fun checkRustStatus(): String {
        return try {
            val initialized = NativeKeyLayout.isLayoutInitialized()
            val keyCount = NativeKeyLayout.getKeyCount()
            
            if (initialized) {
                "Rust: Layout initialized with $keyCount keys"
            } else {
                "Rust: Layout NOT initialized"
            }
        } catch (e: Exception) {
            "Rust: Error checking status - ${e.message}"
        }
    }
}
