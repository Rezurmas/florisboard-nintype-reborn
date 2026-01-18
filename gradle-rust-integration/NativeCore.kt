/*
 * ============================================================================
 * NativeCore.kt - Kotlin JNI Bindings dla biblioteki Rust
 * ============================================================================
 *
 * Ten plik definiuje interfejs Kotlin do funkcji natywnych napisanych w Rust.
 * Jest to "most" łączący zarządzany kod JVM z kodem natywnym.
 *
 * LOKALIZACJA W PROJEKCIE:
 * lib/native/src/main/kotlin/org/florisboard/libnative/NativeCore.kt
 *
 * ============================================================================
 * JAK DZIAŁA JNI W KOTLIN/JAVA?
 * ============================================================================
 *
 * 1. Deklaracja `external fun` mówi kompilatorowi:
 *    "Ta funkcja jest zaimplementowana w kodzie natywnym"
 *
 * 2. System.loadLibrary() ładuje bibliotekę .so z APK:
 *    APK → lib/<abi>/libfl_native.so → pamięć procesu
 *
 * 3. JVM szuka funkcji o nazwie pasującej do konwencji JNI:
 *    Java_<pakiet>_<klasa>_<metoda>
 *
 * 4. Wywołanie przechodzi przez JNI:
 *    Kotlin → JVM → JNI → libfl_native.so → Rust
 *
 * ============================================================================
 */

package org.florisboard.libnative

import android.util.Log

/**
 * Obiekt singleton zapewniający dostęp do natywnych funkcji Rust.
 *
 * ## Dlaczego `object` zamiast `class`?
 *
 * 1. **Singleton** - biblioteka natywna jest ładowana raz dla całego procesu
 * 2. **Statyczne metody** - JNI funkcje w Rust są zadeklarowane jako statyczne
 * 3. **Thread-safe inicjalizacja** - Kotlin gwarantuje bezpieczną inicjalizację
 *
 * ## Lifecycle biblioteki natywnej
 *
 * ```
 * ┌─────────────────────────────────────────────────────────────────┐
 * │  App Start                                                      │
 * │      ↓                                                          │
 * │  NativeCore.helloWorld() ← pierwsze użycie                      │
 * │      ↓                                                          │
 * │  init { System.loadLibrary("fl_native") }                       │
 * │      ↓                                                          │
 * │  Android ładuje lib/arm64-v8a/libfl_native.so                   │
 * │      ↓                                                          │
 * │  Biblioteka pozostaje w pamięci do końca procesu                │
 * └─────────────────────────────────────────────────────────────────┘
 * ```
 *
 * ## Bezpieczeństwo wątków
 *
 * Funkcje natywne mogą być wywoływane z wielu wątków jednocześnie.
 * Kod Rust musi być thread-safe (użyj Mutex, RwLock, atomics).
 */
object NativeCore {

    // =========================================================================
    // TAG dla logów - używany w Log.d(), Log.e(), etc.
    // =========================================================================
    private const val TAG = "NativeCore"

    // =========================================================================
    // BLOK INICJALIZACJI - ładowanie biblioteki natywnej
    // =========================================================================
    /**
     * Blok `init` jest wykonywany DOKŁADNIE RAZ, przy pierwszym dostępie
     * do obiektu NativeCore.
     *
     * ## System.loadLibrary()
     *
     * Ta metoda:
     * 1. Szuka biblioteki w APK: `lib/<abi>/lib<name>.so`
     * 2. Kopiuje ją do prywatnego katalogu aplikacji (jeśli potrzebne)
     * 3. Wywołuje dlopen() aby załadować do pamięci
     * 4. Wywołuje JNI_OnLoad() jeśli istnieje (opcjonalne)
     *
     * ## Nazwa biblioteki
     *
     * Argument to nazwa BEZ prefiksu "lib" i sufiksu ".so":
     * - loadLibrary("fl_native") → szuka libfl_native.so
     *
     * ## Obsługa błędów
     *
     * Jeśli biblioteka nie zostanie znaleziona lub nie da się załadować,
     * rzucany jest UnsatisfiedLinkError. Aplikacja się crashuje.
     *
     * Typowe przyczyny błędów:
     * - Brak biblioteki dla danego ABI w APK
     * - Brakujące zależności natywne (np. libc++_shared.so)
     * - Niezgodność wersji NDK
     */
    init {
        try {
            // Załaduj bibliotekę natywną Rust
            // Android automatycznie wybiera właściwe ABI (arm64-v8a, x86_64, etc.)
            System.loadLibrary("fl_native")
            Log.d(TAG, "✅ Biblioteka fl_native załadowana pomyślnie")
        } catch (e: UnsatisfiedLinkError) {
            // Loguj szczegóły błędu - bardzo pomocne przy debugowaniu
            Log.e(TAG, "❌ Nie można załadować biblioteki natywnej!", e)
            Log.e(TAG, "ABI urządzenia: ${android.os.Build.SUPPORTED_ABIS.joinToString()}")
            
            // Re-throw aby aplikacja się crashowała z czytelnym błędem
            // Lepsze niż ciche fale i crashe później
            throw e
        }
    }

    // =========================================================================
    // FUNKCJE ZEWNĘTRZNE (EXTERNAL) - zaimplementowane w Rust
    // =========================================================================

    /**
     * Zwraca prosty string powitalny z Rust.
     *
     * ## Sygnatura JNI
     *
     * Ta deklaracja odpowiada funkcji Rust:
     * ```rust
     * #[no_mangle]
     * pub extern "system" fn Java_org_florisboard_libnative_NativeCore_helloWorld(
     *     env: JNIEnv,
     *     _class: JClass,
     * ) -> jstring
     * ```
     *
     * ## Konwersja typów
     *
     * | Kotlin      | JNI       | Rust            |
     * |-------------|-----------|-----------------|
     * | String      | jstring   | JString/jstring |
     * | (return)    | jstring   | jstring         |
     *
     * ## Użycie
     *
     * ```kotlin
     * val message = NativeCore.helloWorld()
     * Log.d("Test", message)  // "Hello from Rust! 🦀"
     * ```
     *
     * @return String z Rust
     * @throws RuntimeException jeśli Rust rzuci wyjątek
     */
    external fun helloWorld(): String

    /**
     * Dodaje dwie liczby całkowite.
     *
     * ## Typy prymitywne
     *
     * Dla typów prymitywnych (Int, Long, Float, Double, Boolean)
     * JNI wykonuje bezpośrednie mapowanie bez kopiowania:
     *
     * | Kotlin  | JNI      | Rust   | Rozmiar |
     * |---------|----------|--------|---------|
     * | Int     | jint     | i32    | 4 bytes |
     * | Long    | jlong    | i64    | 8 bytes |
     * | Float   | jfloat   | f32    | 4 bytes |
     * | Double  | jdouble  | f64    | 8 bytes |
     * | Boolean | jboolean | u8     | 1 byte  |
     *
     * To jest BARDZO wydajne - zero alokacji, zero kopiowania.
     *
     * @param a Pierwsza liczba
     * @param b Druga liczba
     * @return Suma a + b
     */
    external fun add(a: Int, b: Int): Int

    /**
     * Generuje spersonalizowane pozdrowienie.
     *
     * ## Obsługa stringów
     *
     * Stringi wymagają alokacji i kopiowania:
     *
     * ```
     * Kotlin String  →  JNI przekazuje jstring  →  Rust kopiuje do String
     *      ↑                                              ↓
     *      └──────────  JNI zwraca jstring  ←────────────┘
     * ```
     *
     * ## Wydajność
     *
     * Każde przekazanie stringa to:
     * - 1 alokacja w pamięci natywnej
     * - 1 kopia danych (UTF-16 → UTF-8 lub odwrotnie)
     *
     * Dla dużych stringów lub częstych wywołań, rozważ alternatywy:
     * - ByteBuffer dla surowych danych
     * - DirectByteBuffer dla zero-copy
     *
     * @param name Imię do pozdrowienia
     * @return Spersonalizowane pozdrowienie
     * @throws IllegalArgumentException jeśli name jest null lub niepoprawny
     */
    external fun greet(name: String): String

    // =========================================================================
    // FUNKCJE POMOCNICZE - wrapper wokół external fun
    // =========================================================================

    /**
     * Bezpieczna wersja helloWorld() z obsługą błędów.
     *
     * Wrappery są przydatne gdy chcemy:
     * 1. Dodać logowanie
     * 2. Obsłużyć wyjątki
     * 3. Dodać cache lub rate-limiting
     * 4. Zmierzyć czas wykonania
     *
     * @return String z Rust lub komunikat błędu
     */
    fun safeHelloWorld(): String {
        return try {
            val startTime = System.nanoTime()
            val result = helloWorld()
            val duration = (System.nanoTime() - startTime) / 1_000_000.0
            
            Log.d(TAG, "helloWorld() wykonane w ${duration}ms")
            result
        } catch (e: Exception) {
            Log.e(TAG, "Błąd w helloWorld()", e)
            "Błąd: ${e.message}"
        }
    }

    /**
     * Testuje czy biblioteka natywna działa poprawnie.
     *
     * Przydatne do weryfikacji po aktualizacji biblioteki.
     *
     * @return true jeśli wszystkie testy przeszły
     */
    fun runSelfTest(): Boolean {
        return try {
            // Test 1: Podstawowe ładowanie
            val hello = helloWorld()
            require(hello.isNotEmpty()) { "helloWorld() zwróciło pusty string" }
            Log.d(TAG, "Test 1 (helloWorld): ✅ '$hello'")

            // Test 2: Arytmetyka
            val sum = add(2, 3)
            require(sum == 5) { "add(2, 3) = $sum, oczekiwano 5" }
            Log.d(TAG, "Test 2 (add): ✅ 2 + 3 = $sum")

            // Test 3: Obsługa stringów
            val greeting = greet("Android")
            require(greeting.contains("Android")) { "greet() nie zawiera imienia" }
            Log.d(TAG, "Test 3 (greet): ✅ '$greeting'")

            Log.i(TAG, "═══════════════════════════════════════")
            Log.i(TAG, "  WSZYSTKIE TESTY PRZESZŁY POMYŚLNIE")
            Log.i(TAG, "═══════════════════════════════════════")
            true
        } catch (e: Exception) {
            Log.e(TAG, "═══════════════════════════════════════")
            Log.e(TAG, "  TEST FAILED: ${e.message}")
            Log.e(TAG, "═══════════════════════════════════════", e)
            false
        }
    }
}


// =============================================================================
// PRZYKŁAD UŻYCIA W ACTIVITY/FRAGMENT
// =============================================================================
//
// class MainActivity : AppCompatActivity() {
//     override fun onCreate(savedInstanceState: Bundle?) {
//         super.onCreate(savedInstanceState)
//
//         // Proste wywołanie
//         val message = NativeCore.helloWorld()
//         Log.d("MainActivity", message)
//
//         // Arytmetyka
//         val result = NativeCore.add(10, 20)
//         Log.d("MainActivity", "10 + 20 = $result")
//
//         // Pozdrowienie
//         val greeting = NativeCore.greet("Użytkownik")
//         Log.d("MainActivity", greeting)
//
//         // Self-test
//         if (NativeCore.runSelfTest()) {
//             Toast.makeText(this, "Rust działa! 🦀", Toast.LENGTH_SHORT).show()
//         }
//     }
// }
//
// =============================================================================
// DEBUGOWANIE JNI
// =============================================================================
//
// 1. Sprawdź czy biblioteka .so jest w APK:
//    - Android Studio → Build → Analyze APK...
//    - Rozwiń lib/ → sprawdź czy są katalogi arm64-v8a, x86_64
//
// 2. Sprawdź symbole w bibliotece:
//    - Terminal: nm -D app/build/.../libfl_native.so | grep Java
//    - Powinieneś zobaczyć: Java_org_florisboard_libnative_NativeCore_helloWorld
//
// 3. Logcat filtry:
//    - Tag: NativeCore (nasze logi Kotlin)
//    - Tag: art (błędy JNI/runtime)
//    - Tag: linker (błędy ładowania bibliotek)
//
// 4. Typowe błędy:
//    - UnsatisfiedLinkError: "Library not found"
//      → Brak .so dla ABI urządzenia
//
//    - UnsatisfiedLinkError: "No implementation found for..."
//      → Nazwa funkcji Rust nie pasuje do sygnatury JNI
//
//    - SIGABRT/SIGSEGV
//      → Błąd w kodzie Rust (panic, null pointer, etc.)
//
// =============================================================================
