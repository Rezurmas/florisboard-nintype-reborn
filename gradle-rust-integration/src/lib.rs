// ============================================================================
// lib.rs - Główny moduł Rust z funkcjami JNI
// ============================================================================
//
// Ten plik eksportuje funkcje Rust do świata Java/Kotlin przez JNI
// (Java Native Interface). Jest to "brama" między bezpiecznym kodem Rust
// a zarządzanym środowiskiem JVM.
//
// ============================================================================

// Crate-level lint configuration
#![allow(dead_code)]                   // Unused fields kept for API completeness
#![allow(clippy::not_unsafe_ptr_arg_deref)]  // JNI raw pointer handling
#![allow(unused_doc_comments)]         // Module-level educational essays

// Deklaracja modułów
pub mod logging;
pub mod types;
pub mod state;
pub mod kalman;
pub mod resample;
pub mod trie;
pub mod dictionary;
pub mod scoring;
pub mod dual_search;
pub mod key_layout;

// Import biblioteki JNI dla Rust
use jni::JNIEnv;
use jni::objects::{JClass, JString};
use jni::sys::{jstring, jint, jlong, jfloat, jboolean, jfloatArray, jobjectArray, JNI_TRUE, JNI_FALSE};

// Import logowania
use log::error;

/// ============================================================================
/// # DOKUMENTACJA SZKOLENIOWA: extern "C" i FFI w Rust
/// ============================================================================
///
/// ## Co to jest FFI (Foreign Function Interface)?
///
/// FFI to mechanizm pozwalający kodowi napisanemu w jednym języku wywoływać
/// funkcje napisane w innym języku. W przypadku Android:
///
/// ```text
///   Kotlin/Java  ←───JNI───→  Rust/C/C++
///     (JVM)                    (Native)
/// ```
///
/// ## Dlaczego `extern "C"`?
///
/// ```rust
/// #[no_mangle]
/// pub extern "C" fn my_function() { }
/// //        ^^^^^^
/// //        To jest kluczowe!
/// ```
///
/// ### Problem: Name Mangling
///
/// Kompilatory C++ i Rust stosują "name mangling" - zmieniają nazwy funkcji
/// aby obsługiwać przeciążanie i moduły:
///
/// ```text
/// Rust:   fn add(a: i32, b: i32) -> i32
/// Symbol: _ZN4demo3add17h8a9b2c3d4e5f6g7hE  ← nieczytelne!
/// ```
///
/// JNI szuka funkcji po DOKŁADNEJ nazwie, np.:
/// `Java_org_florisboard_libnative_NativeCore_helloWorld`
///
/// ### Rozwiązanie: extern "C"
///
/// `extern "C"` nakazuje kompilatorowi użycie konwencji wywoływania C:
/// - Brak name manglingu
/// - Standardowy ABI (Application Binary Interface)
/// - Kompatybilność z każdym językiem
///
/// `#[no_mangle]` dodatkowo wyłącza mangling nazwy samej funkcji.
///
/// ## Co to jest JNIEnv?
///
/// `JNIEnv` to "środowisko" JNI - wskaźnik do tablicy funkcji JVM:
///
/// ```text
/// ┌─────────────────────────────────────────────────────────────┐
/// │                         JNIEnv                              │
/// ├─────────────────────────────────────────────────────────────┤
/// │  GetStringUTFChars()   - pobierz string z Javy              │
/// │  NewStringUTF()        - utwórz string dla Javy             │
/// │  GetArrayLength()      - długość tablicy                    │
/// │  FindClass()           - znajdź klasę Java                  │
/// │  GetMethodID()         - pobierz ID metody                  │
/// │  CallObjectMethod()    - wywołaj metodę obiektu             │
/// │  ... setki innych ...                                       │
/// └─────────────────────────────────────────────────────────────┘
/// ```
///
/// W Rust, `JNIEnv` jest opakowaniem (wrapper) które:
/// 1. Zarządza czasem życia referencji Java
/// 2. Konwertuje typy między Rust i Java
/// 3. Obsługuje wyjątki Java
///
/// ## Dlaczego FFI jest niebezpieczne (Unsafe)?
///
/// ### Problemy z bezpieczeństwem pamięci:
///
/// 1. **Brak garbage collectora po stronie Rust**
///    ```rust
///    // Java przekazuje obiekt → Rust musi go zwolnić!
///    let string = env.get_string(&input)?;
///    // Jeśli zapomnimy, to memory leak!
///    ```
///
/// 2. **Nieprawidłowe wskaźniki**
///    ```rust
///    // Java może przekazać null
///    let obj: JObject = ...; // może być null!
///    // Rust nie ma nullowalnych referencji - undefined behavior!
///    ```
///
/// 3. **Data races**
///    ```rust
///    // Java jest wielowątkowa
///    // Ten sam obiekt może być modyfikowany z innego wątku!
///    ```
///
/// 4. **Wyjątki Java**
///    ```rust
///    // Metoda Java może rzucić wyjątek
///    // Rust musi to sprawdzić, inaczej UB (Undefined Behavior)
///    if env.exception_check()? {
///        return std::ptr::null_mut();
///    }
///    ```
///
/// ### Jak biblioteka `jni` chroni nas przed błędami?
///
/// Biblioteka `jni` używa:
/// - **Result<T, Error>** zamiast kodów błędów
/// - **RAII** do automatycznego zwalniania zasobów
/// - **Phantom lifetimes** do śledzenia czasu życia referencji
///
/// ```rust
/// // Zamiast surowego JNI:
/// let chars = (*env).GetStringUTFChars(env, jstring, null);
/// // ...użycie...
/// (*env).ReleaseStringUTFChars(env, jstring, chars);  // łatwo zapomnieć!
///
/// // Biblioteka jni robi to automatycznie:
/// let rust_string: String = env.get_string(&jstring)?.into();
/// // Automatycznie zwolnione gdy rust_string wychodzi z zakresu
/// ```
///
/// ## Konwencja nazewnictwa JNI
///
/// Nazwa funkcji MUSI pasować do sygnatury Java:
///
/// ```text
/// Java:   package org.florisboard.libnative
///         class NativeCore
///         method helloWorld()
///
/// Rust:   Java_org_florisboard_libnative_NativeCore_helloWorld
///              └──────────┬───────────┘ └────┬────┘ └────┬────┘
///                    pakiet           klasa         metoda
/// ```
///
/// Kropki (.) są zamieniane na podkreślenia (_).
///
/// ## Typy JNI
///
/// | Java Type  | JNI Type    | Rust Type (jni crate) |
/// |------------|-------------|----------------------|
/// | void       | void        | ()                   |
/// | boolean    | jboolean    | jni::sys::jboolean   |
/// | byte       | jbyte       | i8                   |
/// | char       | jchar       | u16                  |
/// | short      | jshort      | i16                  |
/// | int        | jint        | i32                  |
/// | long       | jlong       | i64                  |
/// | float      | jfloat      | f32                  |
/// | double     | jdouble     | f64                  |
/// | String     | jstring     | JString              |
/// | Object     | jobject     | JObject              |
/// | Class      | jclass      | JClass               |
///
// ============================================================================

/// Prosta funkcja testowa wywoływana z Kotlin/Java.
///
/// # Sygnatura JNI
///
/// Ta funkcja odpowiada metodzie Kotlin:
/// ```kotlin
/// external fun helloWorld(): String
/// ```
///
/// # Parametry
///
/// * `env` - Środowisko JNI, wskaźnik do funkcji JVM
/// * `_class` - Klasa Java z której wywołano metodę (unused dla static)
///
/// # Zwraca
///
/// Wskaźnik do nowego stringa Java (`jstring`).
/// Null w przypadku błędu (sprawdź `env.exception_check()`).
///
/// # Safety
///
/// Ta funkcja jest `extern "C"` więc:
/// 1. Nie może panikować - panika przez FFI = Undefined Behavior
/// 2. Musi zwrócić poprawny jstring lub null
/// 3. Musi obsłużyć wszystkie błędy wewnętrznie
///
/// # Przykład użycia w Kotlin
///
/// ```kotlin
/// val message = NativeCore.helloWorld()
/// Log.d("RustCore", message)  // "Hello from Rust! 🦀"
/// ```
#[no_mangle]
pub extern "system" fn Java_org_florisboard_libnative_NativeCore_helloWorld(
    // JNIEnv - środowisko JNI
    // Używamy `mut` bo wiele operacji JNI modyfikuje stan wewnętrzny
    mut env: JNIEnv,
    
    // JClass - klasa Java z której wywołano metodę
    // Prefiks _ oznacza że celowo nie używamy tej zmiennej
    // (wymagana przez JNI ale niepotrzebna dla metod statycznych)
    _class: JClass,
) -> jstring {
    // -------------------------------------------------------------------------
    // Wiadomość do zwrócenia
    // -------------------------------------------------------------------------
    let message = "Hello from Rust! 🦀 FFI działa poprawnie.";
    
    // -------------------------------------------------------------------------
    // Logowanie do Android Logcat
    // -------------------------------------------------------------------------
    // Inicjalizujemy logger (bezpieczne do wielokrotnego wywołania)
    crate::logging::init();
    
    // Teraz możemy logować - pojawi się w Logcat pod tagiem "NintypeRust"
    log::info!("helloWorld() called from Kotlin/Java");
    log::debug!("Returning message: {}", message);
    
    // -------------------------------------------------------------------------
    // Konwersja Rust String → Java String
    // -------------------------------------------------------------------------
    // env.new_string() tworzy nowy obiekt java.lang.String
    // Zwraca Result<JString, Error>
    //
    // WAŻNE: new_string() automatycznie:
    // 1. Konwertuje UTF-8 (Rust) → Modified UTF-8 (Java)
    // 2. Alokuje pamięć na stercie Java (GC będzie zarządzał)
    // 3. Zwraca lokalną referencję (ważną do końca wywołania JNI)
    match env.new_string(message) {
        Ok(java_string) => {
            // .into_raw() konwertuje JString → jstring (surowy wskaźnik)
            // To jest wymagane bo zwracamy przez FFI
            java_string.into_raw()
        }
        Err(e) => {
            // ----------------------------------------------------------------
            // Obsługa błędów w FFI
            // ----------------------------------------------------------------
            // NIE MOŻEMY użyć panic!() - to spowodowałoby UB
            // NIE MOŻEMY zwrócić Err - FFI nie rozumie Result
            //
            // Zamiast tego:
            // 1. Logujemy błąd (jeśli możliwe)
            // 2. Rzucamy wyjątek Java (opcjonalnie)
            // 3. Zwracamy null
            
            // Próba rzucenia wyjątku Java
            // throw_new() nie panikuje, zwraca Result
            let _ = env.throw_new(
                "java/lang/RuntimeException",
                format!("Rust error: {:?}", e)
            );
            
            // Zwróć null - Java zobaczy NullPointerException lub nasz wyjątek
            std::ptr::null_mut()
        }
    }
}

/// Funkcja dodająca dwie liczby - prosty przykład bez obsługi stringów.
///
/// # Sygnatura JNI
///
/// ```kotlin
/// external fun add(a: Int, b: Int): Int
/// ```
///
/// # Typy prymitywne
///
/// Dla typów prymitywnych (int, long, float, double) konwersja jest
/// automatyczna - mają identyczną reprezentację binarną w Rust i Java.
///
/// To jest ZNACZNIE prostsze niż obsługa obiektów!
#[no_mangle]
pub extern "system" fn Java_org_florisboard_libnative_NativeCore_add(
    _env: JNIEnv,      // Nieużywane dla prostych operacji
    _class: JClass,    // Nieużywane dla metod statycznych
    a: i32,            // jint mapuje się bezpośrednio na i32
    b: i32,
) -> i32 {
    // Prosta arytmetyka - zero overhead, zero alokacji
    a + b
}

/// Funkcja przyjmująca string z Javy i zwracająca zmodyfikowany string.
///
/// # Obsługa stringów JNI
///
/// Stringi Java (java.lang.String) używają Modified UTF-8, podczas gdy
/// Rust używa standardowego UTF-8. Biblioteka `jni` obsługuje konwersję.
///
/// ## Przepływ danych:
///
/// ```text
/// Java String → JNI → jstring → JString → &str → String (Rust)
///                                                    ↓
/// Java String ← JNI ← jstring ← JString ← &str ← String (Rust)
/// ```
///
/// ## Lifetime i bezpieczeństwo pamięci
///
/// Kiedy pobieramy zawartość stringa Java:
/// 1. JNI tworzy kopię w pamięci natywnej
/// 2. Ta kopia żyje dopóki nie wywołamy Release
/// 3. Biblioteka `jni` robi to automatycznie (RAII)
#[no_mangle]
pub extern "system" fn Java_org_florisboard_libnative_NativeCore_greet(
    mut env: JNIEnv,
    _class: JClass,
    name: JString,  // String z Javy, opakowany w bezpieczny typ
) -> jstring {
    // -------------------------------------------------------------------------
    // Pobierz zawartość stringa Java
    // -------------------------------------------------------------------------
    // get_string() zwraca Result<JavaStr, Error>
    // JavaStr implementuje Deref<Target=str> więc możemy używać jak &str
    //
    // UWAGA: JavaStr trzyma referencję do JNIEnv!
    // To oznacza że nie można go używać po zakończeniu funkcji JNI.
    let name_str: String = match env.get_string(&name) {
        Ok(java_str) => {
            // .into() konwertuje JavaStr → String (kopiuje dane)
            // Po tej operacji mamy własność danych i nie zależymy od JNI
            java_str.into()
        }
        Err(_) => {
            // Błąd pobierania stringa (np. null, invalid UTF-8)
            let _ = env.throw_new(
                "java/lang/IllegalArgumentException",
                "Invalid string argument"
            );
            return std::ptr::null_mut();
        }
    };
    
    // -------------------------------------------------------------------------
    // Przetwarzanie w Rust
    // -------------------------------------------------------------------------
    // Tu możemy robić cokolwiek z danymi - jesteśmy w bezpiecznym Rust!
    let greeting = format!("Witaj, {}! Pozdrowienia z Rust 🦀", name_str);
    
    // -------------------------------------------------------------------------
    // Zwróć nowy string do Javy
    // -------------------------------------------------------------------------
    match env.new_string(&greeting) {
        Ok(output) => output.into_raw(),
        Err(_) => {
            let _ = env.throw_new(
                "java/lang/RuntimeException",
                "Failed to create greeting string"
            );
            std::ptr::null_mut()
        }
    }
}


// =============================================================================
// JNI: Dictionary Loading API
// =============================================================================

use jni::objects::JByteArray;

/// Ładuje słownik z tablicy bajtów.
///
/// # JNI Signature
/// ```kotlin
/// external fun loadDictionary(data: ByteArray, format: Int): Int
/// ```
///
/// # Argumenty
/// * `data` - Surowe bajty słownika (UTF-8)
/// * `format` - 0=PlainText, 1=FrequencyTab, 2=FrequencyCsv
///
/// # Zwraca
/// Liczba załadowanych słów lub kod błędu (<0).
#[no_mangle]
pub extern "system" fn Java_org_florisboard_libnative_NativeDictionary_loadDictionary(
    env: JNIEnv,
    _class: JClass,
    data: JByteArray,
    format: jint,
) -> jint {
    // Inicjalizuj logger
    crate::logging::init();
    
    // Konwertuj JByteArray na Vec<u8>
    let bytes: Vec<u8> = match env.convert_byte_array(&data) {
        Ok(b) => b,
        Err(e) => {
            error!("Failed to convert byte array: {:?}", e);
            return -1;
        }
    };
    
    // Mapuj format
    let dict_format = match format {
        0 => dictionary::DictionaryFormat::PlainText,
        1 => dictionary::DictionaryFormat::FrequencyTabSeparated,
        2 => dictionary::DictionaryFormat::FrequencyCsv,
        _ => {
            error!("Unknown dictionary format: {}", format);
            return -2;
        }
    };
    
    // Załaduj słownik
    match dictionary::load_global_dictionary(&bytes, dict_format) {
        Ok(word_count) => word_count as jint,
        Err(e) => {
            error!("Dictionary load failed: {}", e);
            -3
        }
    }
}

/// Sprawdza czy słowo istnieje w słowniku.
///
/// # JNI Signature
/// ```kotlin
/// external fun contains(word: String): Boolean
/// ```
#[no_mangle]
pub extern "system" fn Java_org_florisboard_libnative_NativeDictionary_contains(
    mut env: JNIEnv,
    _class: JClass,
    word: JString,
) -> jboolean {
    let word_str: String = match env.get_string(&word) {
        Ok(s) => s.into(),
        Err(_) => return JNI_FALSE,
    };
    
    if dictionary::dictionary_contains(&word_str) {
        JNI_TRUE
    } else {
        JNI_FALSE
    }
}

/// Sprawdza czy prefix istnieje w słowniku.
///
/// # JNI Signature
/// ```kotlin
/// external fun hasPrefix(prefix: String): Boolean
/// ```
#[no_mangle]
pub extern "system" fn Java_org_florisboard_libnative_NativeDictionary_hasPrefix(
    mut env: JNIEnv,
    _class: JClass,
    prefix: JString,
) -> jboolean {
    let prefix_str: String = match env.get_string(&prefix) {
        Ok(s) => s.into(),
        Err(_) => return JNI_FALSE,
    };
    
    if dictionary::dictionary_has_prefix(&prefix_str) {
        JNI_TRUE
    } else {
        JNI_FALSE
    }
}

/// Zwraca sugestie dla prefiksu.
///
/// # JNI Signature
/// ```kotlin
/// external fun getSuggestions(prefix: String, limit: Int): Array<String>
/// ```
#[no_mangle]
pub extern "system" fn Java_org_florisboard_libnative_NativeDictionary_getSuggestions(
    mut env: JNIEnv,
    _class: JClass,
    prefix: JString,
    limit: jint,
) -> jobjectArray {
    let prefix_str: String = match env.get_string(&prefix) {
        Ok(s) => s.into(),
        Err(_) => {
            // Zwróć pustą tablicę w przypadku błędu
            return create_empty_string_array(&mut env);
        }
    };
    
    let suggestions = dictionary::dictionary_suggestions(&prefix_str, limit as usize);
    
    // Konwertuj Vec<String> na Java String[]
    create_java_string_array(&mut env, &suggestions)
}

/// Tworzy pustą tablicę String[] w Javie.
fn create_empty_string_array(env: &mut JNIEnv) -> jobjectArray {
    let string_class = match env.find_class("java/lang/String") {
        Ok(c) => c,
        Err(_) => return std::ptr::null_mut(),
    };
    
    match env.new_object_array(0, &string_class, JString::default()) {
        Ok(arr) => arr.into_raw(),
        Err(_) => std::ptr::null_mut(),
    }
}

/// Konwertuje Vec<String> na Java String[].
fn create_java_string_array(env: &mut JNIEnv, strings: &[String]) -> jobjectArray {
    let string_class = match env.find_class("java/lang/String") {
        Ok(c) => c,
        Err(_) => return std::ptr::null_mut(),
    };
    
    let array = match env.new_object_array(strings.len() as i32, &string_class, JString::default()) {
        Ok(arr) => arr,
        Err(_) => return std::ptr::null_mut(),
    };
    
    for (i, s) in strings.iter().enumerate() {
        let jstr = match env.new_string(s) {
            Ok(js) => js,
            Err(_) => continue,
        };
        
        if env.set_object_array_element(&array, i as i32, &jstr).is_err() {
            continue;
        }
    }
    
    array.into_raw()
}

// =============================================================================
// JNI: Gesture Touch Event Handling
// =============================================================================

use std::sync::OnceLock;

/// Globalny menedżer gestów (singleton).
static GESTURE_MANAGER: OnceLock<dual_search::DualSearchManager> = OnceLock::new();

/// Pobiera lub tworzy globalny menedżer gestów.
fn get_gesture_manager() -> &'static dual_search::DualSearchManager {
    GESTURE_MANAGER.get_or_init(|| {
        log::info!("Creating global DualSearchManager");
        dual_search::DualSearchManager::new()
    })
}

/// Obsługuje zdarzenie TOUCH_DOWN.
///
/// # JNI Signature
/// ```kotlin
/// external fun onTouchDown(pointerId: Int, x: Float, y: Float, timestamp: Long)
/// ```
#[no_mangle]
pub extern "system" fn Java_org_florisboard_libnative_NativeGesture_onTouchDown(
    _env: JNIEnv,
    _class: JClass,
    pointer_id: jint,
    x: jfloat,
    y: jfloat,
    timestamp: jlong,
) {
    crate::logging::init();
    
    let point = types::TouchPoint::new(pointer_id, x, y, timestamp);
    get_gesture_manager().on_touch_down(pointer_id, point);
    
    log::debug!("JNI: onTouchDown(id={}, x={:.1}, y={:.1}, t={})", 
        pointer_id, x, y, timestamp);
}

/// Obsługuje zdarzenie TOUCH_MOVE.
///
/// Może być wywoływane wiele razy dla batched events.
#[no_mangle]
pub extern "system" fn Java_org_florisboard_libnative_NativeGesture_onTouchMove(
    _env: JNIEnv,
    _class: JClass,
    pointer_id: jint,
    x: jfloat,
    y: jfloat,
    timestamp: jlong,
) {
    let point = types::TouchPoint::new(pointer_id, x, y, timestamp);
    get_gesture_manager().on_touch_move(pointer_id, point);
}

/// Obsługuje zdarzenie TOUCH_UP.
///
/// Uruchamia asynchroniczne wyszukiwanie słów.
#[no_mangle]
pub extern "system" fn Java_org_florisboard_libnative_NativeGesture_onTouchUp(
    _env: JNIEnv,
    _class: JClass,
    pointer_id: jint,
    x: jfloat,
    y: jfloat,
    timestamp: jlong,
) {
    let point = types::TouchPoint::new(pointer_id, x, y, timestamp);
    get_gesture_manager().on_touch_up(pointer_id, point);
    
    log::debug!("JNI: onTouchUp(id={}, x={:.1}, y={:.1}) - search spawned", 
        pointer_id, x, y);
}

/// Obsługuje zdarzenie TOUCH_CANCEL.
#[no_mangle]
pub extern "system" fn Java_org_florisboard_libnative_NativeGesture_onTouchCancel(
    _env: JNIEnv,
    _class: JClass,
    pointer_id: jint,
) {
    get_gesture_manager().reset();
    
    log::debug!("JNI: onTouchCancel(id={})", pointer_id);
}

/// Odpytuje o wyniki wyszukiwania (non-blocking).
///
/// # JNI Signature
/// ```kotlin
/// external fun pollSearchResults(): Array<String>
/// ```
#[no_mangle]
pub extern "system" fn Java_org_florisboard_libnative_NativeGesture_pollSearchResults(
    mut env: JNIEnv,
    _class: JClass,
) -> jobjectArray {
    let manager = get_gesture_manager();
    
    // Sprawdź czy są wyniki
    if let Some(result) = manager.poll_result() {
        log::info!(
            "JNI: pollSearchResults() - returning {} candidates for finger {}",
            result.candidates.len(),
            result.pointer_id
        );
        
        // Konwertuj kandydatów na listę słów
        let words: Vec<String> = result.candidates
            .iter()
            .map(|c| c.word.clone())
            .collect();
        
        return create_java_string_array(&mut env, &words);
    }
    
    // Brak wyników - zwróć pustą tablicę
    create_empty_string_array(&mut env)
}

// =============================================================================
// JNI: Trail Rendering - Smoothed Points
// =============================================================================


/// Pobiera wygładzone punkty dla danego palca.
///
/// # JNI Signature
/// ```kotlin
/// external fun getSmoothedPoints(fingerId: Int): FloatArray
/// ```
///
/// # Zwraca
/// Tablicę float [x0, y0, x1, y1, ...] z wygładzonymi punktami.
#[no_mangle]
pub extern "system" fn Java_org_florisboard_libnative_NativeTrail_getSmoothedPoints(
    env: JNIEnv,
    _class: JClass,
    finger_id: jint,
) -> jfloatArray {
    let manager = get_gesture_manager();
    
    // Pobierz punkty z bufora palca
    // Na razie zwracamy surowe punkty - w produkcji będą wygładzone przez Kalman
    if let Ok(fingers) = manager.fingers.read() {
        let idx = (finger_id as usize) % dual_search::MAX_FINGERS;
        let points = &fingers[idx].points;
        
        if points.is_empty() {
            return create_empty_float_array(&env);
        }
        
        // Konwertuj TouchPoints na flat array [x0, y0, x1, y1, ...]
        let flat_points: Vec<f32> = points.iter()
            .flat_map(|p| [p.x, p.y])
            .collect();
        
        return create_java_float_array(&env, &flat_points);
    }
    
    create_empty_float_array(&env)
}

/// Czyści bufor punktów dla danego palca.
#[no_mangle]
pub extern "system" fn Java_org_florisboard_libnative_NativeTrail_clearPoints(
    _env: JNIEnv,
    _class: JClass,
    finger_id: jint,
) {
    let manager = get_gesture_manager();
    
    if let Ok(mut fingers) = manager.fingers.write() {
        let idx = (finger_id as usize) % dual_search::MAX_FINGERS;
        fingers[idx].points.clear();
    }
}

/// Sprawdza czy palec jest aktywny.
#[no_mangle]
pub extern "system" fn Java_org_florisboard_libnative_NativeTrail_isFingerActive(
    _env: JNIEnv,
    _class: JClass,
    finger_id: jint,
) -> jboolean {
    let manager = get_gesture_manager();
    
    if manager.is_finger_active(finger_id) {
        JNI_TRUE
    } else {
        JNI_FALSE
    }
}

/// Tworzy pustą tablicę float w Javie.
fn create_empty_float_array(env: &JNIEnv) -> jfloatArray {
    match env.new_float_array(0) {
        Ok(arr) => arr.into_raw(),
        Err(_) => std::ptr::null_mut(),
    }
}

/// Konwertuje Vec<f32> na Java float[].
fn create_java_float_array(env: &JNIEnv, values: &[f32]) -> jfloatArray {
    match env.new_float_array(values.len() as i32) {
        Ok(arr) => {
            if env.set_float_array_region(&arr, 0, values).is_ok() {
                arr.into_raw()
            } else {
                std::ptr::null_mut()
            }
        }
        Err(_) => std::ptr::null_mut(),
    }
}

// =============================================================================
// JNI: Settings from Kotlin
// =============================================================================


/// Globalne ustawienia Nintype.
#[derive(Debug, Clone)]
pub struct NintypeConfig {
    pub enabled: bool,
    pub debug_visuals: bool,
    pub sensitivity: f32,
    pub kalman_smoothing: f32,
    pub min_swipe_length: i32,
    pub dual_swipe_enabled: bool,
    pub frequency_weight: f32,
}

impl Default for NintypeConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            debug_visuals: false,
            sensitivity: 1.0,
            kalman_smoothing: 0.5,
            min_swipe_length: 50,
            dual_swipe_enabled: true,
            frequency_weight: 0.3,
        }
    }
}

/// Globalny config (thread-safe)
static NINTYPE_CONFIG: OnceLock<std::sync::RwLock<NintypeConfig>> = OnceLock::new();

fn get_config() -> &'static std::sync::RwLock<NintypeConfig> {
    NINTYPE_CONFIG.get_or_init(|| std::sync::RwLock::new(NintypeConfig::default()))
}

/// Pobiera kopię aktualnej konfiguracji.
pub fn get_nintype_config() -> NintypeConfig {
    get_config().read().map(|c| c.clone()).unwrap_or_default()
}

// --- JNI Functions ---

#[no_mangle]
pub extern "system" fn Java_org_florisboard_libnative_NativeSettings_setEnabled(
    _env: JNIEnv,
    _class: JClass,
    enabled: jboolean,
) {
    if let Ok(mut config) = get_config().write() {
        config.enabled = enabled != 0;
        log::info!("Settings: enabled = {}", config.enabled);
    }
}

#[no_mangle]
pub extern "system" fn Java_org_florisboard_libnative_NativeSettings_setDebugVisuals(
    _env: JNIEnv,
    _class: JClass,
    enabled: jboolean,
) {
    if let Ok(mut config) = get_config().write() {
        config.debug_visuals = enabled != 0;
    }
}

#[no_mangle]
pub extern "system" fn Java_org_florisboard_libnative_NativeSettings_setSensitivity(
    _env: JNIEnv,
    _class: JClass,
    sensitivity: jfloat,
) {
    if let Ok(mut config) = get_config().write() {
        config.sensitivity = sensitivity.clamp(0.1, 2.0);
        log::info!("Settings: sensitivity = {}", config.sensitivity);
    }
}

#[no_mangle]
pub extern "system" fn Java_org_florisboard_libnative_NativeSettings_setKalmanSmoothing(
    _env: JNIEnv,
    _class: JClass,
    strength: jfloat,
) {
    if let Ok(mut config) = get_config().write() {
        config.kalman_smoothing = strength.clamp(0.0, 1.0);
    }
}

#[no_mangle]
pub extern "system" fn Java_org_florisboard_libnative_NativeSettings_setMinSwipeLength(
    _env: JNIEnv,
    _class: JClass,
    pixels: jint,
) {
    if let Ok(mut config) = get_config().write() {
        config.min_swipe_length = pixels.clamp(20, 200);
    }
}

#[no_mangle]
pub extern "system" fn Java_org_florisboard_libnative_NativeSettings_setDualSwipeEnabled(
    _env: JNIEnv,
    _class: JClass,
    enabled: jboolean,
) {
    if let Ok(mut config) = get_config().write() {
        config.dual_swipe_enabled = enabled != 0;
    }
}

#[no_mangle]
pub extern "system" fn Java_org_florisboard_libnative_NativeSettings_setFrequencyWeight(
    _env: JNIEnv,
    _class: JClass,
    weight: jfloat,
) {
    if let Ok(mut config) = get_config().write() {
        config.frequency_weight = weight.clamp(0.0, 1.0);
    }
}

#[no_mangle]
pub extern "system" fn Java_org_florisboard_libnative_NativeSettings_getSettingsJson(
    env: JNIEnv,
    _class: JClass,
) -> jstring {
    let config = get_nintype_config();
    
    let json = format!(
        r#"{{"enabled":{},"debug_visuals":{},"sensitivity":{},"kalman_smoothing":{},"min_swipe_length":{},"dual_swipe_enabled":{},"frequency_weight":{}}}"#,
        config.enabled,
        config.debug_visuals,
        config.sensitivity,
        config.kalman_smoothing,
        config.min_swipe_length,
        config.dual_swipe_enabled,
        config.frequency_weight
    );
    
    match env.new_string(&json) {
        Ok(s) => s.into_raw(),
        Err(_) => std::ptr::null_mut(),
    }
}

// ============================================================================
// JNI: NativeKeyLayout - Pozycje klawiszy dla DTW
// ============================================================================

/// Ustawia mapę pozycji klawiszy.
///
/// Wywoływane z Kotlin gdy:
/// - Klawiatura jest pierwszy raz wyświetlana
/// - Zmienia się rozmiar (rotacja ekranu)
/// - Zmienia się layout językowy
///
/// # Argumenty
///
/// * `keys_str` - String z literami klawiszy (np. "qwertyuiopasdfghjklzxcvbnm")
/// * `x_positions` - FloatArray z pozycjami X środków klawiszy
/// * `y_positions` - FloatArray z pozycjami Y środków klawiszy
/// * `keyboard_width` - Szerokość klawiatury w pikselach
/// * `keyboard_height` - Wysokość klawiatury w pikselach
#[no_mangle]
pub extern "system" fn Java_org_florisboard_libnative_NativeKeyLayout_setKeyLayout(
    mut env: JNIEnv,
    _class: JClass,
    keys_str: JString,
    x_positions: jfloatArray,
    y_positions: jfloatArray,
    keyboard_width: jfloat,
    keyboard_height: jfloat,
) -> jboolean {
    use std::collections::HashMap;
    
    // Pobierz string z literami
    let keys_rust: String = match env.get_string(&keys_str) {
        Ok(s) => s.into(),
        Err(e) => {
            error!("Failed to get keys string: {:?}", e);
            return JNI_FALSE;
        }
    };
    
    // Pobierz tablice float - konwersja jfloatArray -> JPrimitiveArray
    let x_arr = unsafe { jni::objects::JPrimitiveArray::from_raw(x_positions) };
    let y_arr = unsafe { jni::objects::JPrimitiveArray::from_raw(y_positions) };
    
    let x_len = match env.get_array_length(&x_arr) {
        Ok(len) => len as usize,
        Err(e) => {
            error!("Failed to get x_positions length: {:?}", e);
            return JNI_FALSE;
        }
    };
    
    let y_len = match env.get_array_length(&y_arr) {
        Ok(len) => len as usize,
        Err(e) => {
            error!("Failed to get y_positions length: {:?}", e);
            return JNI_FALSE;
        }
    };
    
    // Sprawdź zgodność rozmiarów
    let key_count = keys_rust.chars().count();
    if key_count != x_len || key_count != y_len {
        error!("Key layout size mismatch: keys={}, x={}, y={}", key_count, x_len, y_len);
        return JNI_FALSE;
    }
    
    if key_count == 0 {
        error!("Empty key layout");
        return JNI_FALSE;
    }
    
    // Kopiuj dane
    let mut x_buf = vec![0.0f32; x_len];
    let mut y_buf = vec![0.0f32; y_len];
    
    if let Err(e) = env.get_float_array_region(&x_arr, 0, &mut x_buf) {
        error!("Failed to copy x_positions: {:?}", e);
        return JNI_FALSE;
    }
    
    if let Err(e) = env.get_float_array_region(&y_arr, 0, &mut y_buf) {
        error!("Failed to copy y_positions: {:?}", e);
        return JNI_FALSE;
    }
    
    // Zbuduj HashMap
    let mut key_map: HashMap<char, (f32, f32)> = HashMap::with_capacity(key_count);
    
    for (i, ch) in keys_rust.chars().enumerate() {
        key_map.insert(ch.to_ascii_lowercase(), (x_buf[i], y_buf[i]));
    }
    
    // Ustaw globalny layout
    key_layout::set_key_layout(key_map, keyboard_width, keyboard_height);
    
    JNI_TRUE
}

/// Sprawdza czy layout klawiszy został zainicjalizowany.
#[no_mangle]
pub extern "system" fn Java_org_florisboard_libnative_NativeKeyLayout_isLayoutInitialized(
    _env: JNIEnv,
    _class: JClass,
) -> jboolean {
    if key_layout::is_layout_initialized() { JNI_TRUE } else { JNI_FALSE }
}

/// Pobiera liczbę klawiszy w layoutcie.
#[no_mangle]
pub extern "system" fn Java_org_florisboard_libnative_NativeKeyLayout_getKeyCount(
    _env: JNIEnv,
    _class: JClass,
) -> jint {
    match crate::key_layout::KEY_LAYOUT.read() {
        Ok(layout) => layout.key_count() as jint,
        Err(_) => 0,
    }
}

