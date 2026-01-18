/*
 * ============================================================================
 * MODULE-LEVEL build.gradle.kts - Konfiguracja modułu lib:native
 * ============================================================================
 * 
 * TEN PLIK ZNAJDUJE SIĘ W: lib/native/build.gradle.kts
 * 
 * Odpowiada za:
 * - Konfigurację kompilacji kodu Kotlin/Java
 * - Konfigurację NDK i CMake dla kodu natywnego (C/C++/Rust)
 * - Definiowanie architektur docelowych (ABI)
 * - Integrację biblioteki .so z APK
 * 
 * ============================================================================
 * PRZEPŁYW BUDOWANIA RUST → ANDROID:
 * ============================================================================
 * 
 *   ┌─────────────────────────────────────────────────────────────────────┐
 *   │  1. Gradle uruchamia task :lib:native:externalNativeBuildDebug      │
 *   └─────────────────────────────────────────────────────────────────────┘
 *                                    │
 *                                    ▼
 *   ┌─────────────────────────────────────────────────────────────────────┐
 *   │  2. AGP wywołuje CMake z parametrami:                               │
 *   │     cmake -DCMAKE_TOOLCHAIN_FILE=<ndk>/build/cmake/android.toolchain│
 *   │           -DANDROID_ABI=arm64-v8a                                   │
 *   │           -DCMAKE_ANDROID_API=24                                    │
 *   └─────────────────────────────────────────────────────────────────────┘
 *                                    │
 *                                    ▼
 *   ┌─────────────────────────────────────────────────────────────────────┐
 *   │  3. CMake wywołuje: cargo rustc --target aarch64-linux-android      │
 *   │     Cargo kompiluje Rust do statycznej biblioteki (.a)              │
 *   └─────────────────────────────────────────────────────────────────────┘
 *                                    │
 *                                    ▼
 *   ┌─────────────────────────────────────────────────────────────────────┐
 *   │  4. CMake linkuje .a + JNI shim → libfl_native.so                   │
 *   └─────────────────────────────────────────────────────────────────────┘
 *                                    │
 *                                    ▼
 *   ┌─────────────────────────────────────────────────────────────────────┐
 *   │  5. AGP kopiuje .so do APK: lib/arm64-v8a/libfl_native.so           │
 *   └─────────────────────────────────────────────────────────────────────┘
 */

import org.jetbrains.kotlin.gradle.dsl.JvmTarget

// ============================================================================
// SEKCJA PLUGINS - Aktywacja wtyczek dla tego modułu
// ============================================================================
plugins {
    // Android Library Plugin - tworzy plik .aar (Android Archive)
    // Różnica od "application": library nie ma AndroidManifest.xml z launcher activity
    alias(libs.plugins.agp.library)
    
    // Kotlin Android - kompilator Kotlin z integracją Android
    alias(libs.plugins.kotlin.android)
    
    // -------------------------------------------------------------------------
    // ALTERNATYWA: Mozilla Rust-Android-Gradle Plugin
    // -------------------------------------------------------------------------
    // Jeśli chcesz użyć wtyczki Mozilla ZAMIAST CMake:
    // 1. Odkomentuj poniższą linię
    // 2. Zakomentuj całą sekcję "externalNativeBuild" w bloku android {}
    // 3. Dodaj blok "cargo {}" na końcu pliku (przykład poniżej)
    //
    // alias(libs.plugins.rust.android)
}

// ============================================================================
// ZMIENNE PROJEKTU - odczytane z gradle.properties
// ============================================================================
// Te zmienne są zdefiniowane w pliku gradle.properties w katalogu głównym:
//   projectMinSdk=24
//   projectCompileSdk=35
val projectMinSdk: String by project
val projectCompileSdk: String by project

// ============================================================================
// KONFIGURACJA KOTLIN
// ============================================================================
kotlin {
    compilerOptions {
        // Wersja bytecode JVM - musi być zgodna z Android minSdk
        // JVM_11 jest wymagane dla Android API 24+
        jvmTarget.set(JvmTarget.JVM_11)
    }
}

// ============================================================================
// GŁÓWNY BLOK ANDROID - konfiguracja modułu Android
// ============================================================================
android {
    // -------------------------------------------------------------------------
    // PODSTAWOWA KONFIGURACJA
    // -------------------------------------------------------------------------
    
    // Namespace = pakiet dla wygenerowanego kodu R.java i BuildConfig
    // UWAGA: To NIE jest applicationId (to dotyczy tylko aplikacji, nie bibliotek)
    namespace = "org.florisboard.libnative"
    
    // compileSdk = wersja Android SDK używana do KOMPILACJI
    // Określa które API są dostępne w kodzie (możesz używać API z tego SDK)
    compileSdk = projectCompileSdk.toInt()
    
    // ndkVersion = DOKŁADNA wersja NDK do użycia
    // NDK (Native Development Kit) zawiera:
    // - Kompilatory C/C++ (clang)
    // - Nagłówki systemowe Android
    // - Biblioteki systemowe (libc, liblog, libandroid, etc.)
    // - CMake toolchain file do cross-kompilacji
    //
    // WAŻNE: Wersja musi być zainstalowana w Android Studio:
    //   Tools → SDK Manager → SDK Tools → NDK (Side by side)
    ndkVersion = tools.versions.ndk.get()  // np. "26.1.10909125"

    // -------------------------------------------------------------------------
    // DEFAULT CONFIG - ustawienia domyślne dla wszystkich wariantów
    // -------------------------------------------------------------------------
    defaultConfig {
        // minSdk = minimalna wersja Android wymagana do uruchomienia
        // Urządzenia z niższą wersją nie zobaczą aplikacji w sklepie
        minSdk = projectMinSdk.toInt()  // np. 24 (Android 7.0 Nougat)

        // ---------------------------------------------------------------------
        // KONFIGURACJA EXTERNAL NATIVE BUILD (CMake)
        // ---------------------------------------------------------------------
        // Ten blok konfiguruje JAK Gradle wywołuje CMake
        externalNativeBuild {
            cmake {
                // targets() = które targety CMake budować
                // W CMakeLists.txt mamy: add_library(fl_native SHARED ...)
                // Gradle zbuduje tylko te wymienione targety
                targets("fl_native")
                
                // arguments() = dodatkowe argumenty przekazywane do CMake
                // -DCMAKE_ANDROID_API ustawia minimalną wersję API dla NDK
                // NDK używa tej wartości do wyboru odpowiednich nagłówków
                arguments(
                    "-DCMAKE_ANDROID_API=$minSdk",
                    
                    // Opcjonalnie: włącz verbose output dla debugowania
                    // "-DCMAKE_VERBOSE_MAKEFILE=ON",
                    
                    // Opcjonalnie: użyj Ninja zamiast Make (szybszy)
                    // "-GNinja",
                )
            }
        }

        // ---------------------------------------------------------------------
        // KONFIGURACJA ABI (Application Binary Interface)
        // ---------------------------------------------------------------------
        // ABI określa architekturę procesora dla której kompilujemy kod natywny
        //
        // DOSTĘPNE ABI w Android NDK:
        // ┌──────────────────┬─────────────────────┬──────────────────────────┐
        // │ ABI              │ Architektura        │ Gdzie używane            │
        // ├──────────────────┼─────────────────────┼──────────────────────────┤
        // │ armeabi-v7a      │ ARM 32-bit          │ Starsze telefony         │
        // │ arm64-v8a        │ ARM 64-bit          │ Większość telefonów 2018+│
        // │ x86              │ Intel 32-bit        │ Stare emulatory          │
        // │ x86_64           │ Intel 64-bit        │ Emulatory, Chromebooki   │
        // └──────────────────┴─────────────────────┴──────────────────────────┘
        //
        // RUST TARGET odpowiadające ABI:
        // arm64-v8a    → aarch64-linux-android
        // armeabi-v7a  → armv7-linux-androideabi  
        // x86_64       → x86_64-linux-android
        // x86          → i686-linux-android
        ndk {
            // Filtruj tylko wybrane ABI
            // Każde dodatkowe ABI zwiększa rozmiar APK!
            abiFilters += listOf(
                "arm64-v8a",  // Główny target: nowoczesne urządzenia ARM
                "x86_64"      // Emulatory Android Studio (Intel/AMD)
                
                // Odkomentuj jeśli potrzebujesz wsparcia dla starszych urządzeń:
                // "armeabi-v7a",  // ARM 32-bit (telefony sprzed 2018)
                // "x86",          // Stare emulatory 32-bit
            )
        }
    }

    // -------------------------------------------------------------------------
    // BUILD TYPES - warianty budowania
    // -------------------------------------------------------------------------
    buildTypes {
        // DEBUG - do developmentu
        debug {
            // isDebuggable pozwala na debugowanie natywnego kodu w Android Studio
            // Wymaga: Run → Edit Configurations → Debugger → Dual (Java + Native)
            isJniDebuggable = true
        }
        
        // RELEASE - do publikacji
        release {
            isMinifyEnabled = false
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
            )
        }
        
        // BETA - dla testerów
        create("beta") {
            isMinifyEnabled = false
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
            )
        }
    }

    // -------------------------------------------------------------------------
    // COMPILE OPTIONS - konfiguracja kompilatora Java
    // -------------------------------------------------------------------------
    compileOptions {
        // Wersja języka Java dla źródeł
        sourceCompatibility = JavaVersion.VERSION_11
        // Wersja bytecode JVM w wynikowych .class
        targetCompatibility = JavaVersion.VERSION_11
    }

    // -------------------------------------------------------------------------
    // SOURCE SETS - lokalizacja plików źródłowych
    // -------------------------------------------------------------------------
    sourceSets {
        maybeCreate("main").apply {
            java {
                // Używamy Kotlin zamiast Java, więc zmieniamy ścieżkę
                srcDirs("src/main/kotlin")
            }
        }
    }

    // -------------------------------------------------------------------------
    // EXTERNAL NATIVE BUILD - ścieżka do CMakeLists.txt
    // -------------------------------------------------------------------------
    // Ten blok mówi Gradle GDZIE znajduje się plik CMakeLists.txt
    // AGP automatycznie:
    // 1. Wykryje ten plik
    // 2. Wygeneruje odpowiednie taski Gradle (externalNativeBuild*)
    // 3. Uruchomi CMake z odpowiednimi parametrami
    externalNativeBuild {
        cmake {
            // Wersja CMake do użycia (musi być zainstalowana w SDK)
            // Tools → SDK Manager → SDK Tools → CMake
            version = tools.versions.cmake.get()  // np. "3.22.1"
            
            // Ścieżka do głównego CMakeLists.txt
            // WZGLĘDNA do katalogu tego modułu (lib/native/)
            path("src/main/rust/CMakeLists.txt")
        }
    }
}

// ============================================================================
// CUSTOM TASKS - zadania pomocnicze dla Rust
// ============================================================================

/**
 * Zadanie czyszczące katalog target/ Cargo
 * Wywoływane automatycznie przez task "clean"
 */
tasks.named("clean") {
    doLast {
        // Usuń skompilowane artefakty Rust
        // Cargo tworzy katalog target/ z dużą ilością plików cache
        val rustTargetDir = file("src/main/rust/target")
        if (rustTargetDir.exists()) {
            println("🦀 Czyszczę artefakty Rust: ${rustTargetDir.absolutePath}")
            rustTargetDir.deleteRecursively()
        }
    }
}

/**
 * Zadanie wyświetlające informacje o konfiguracji NDK
 * Uruchom: ./gradlew :lib:native:printNdkInfo
 */
tasks.register("printNdkInfo") {
    description = "Wyświetla konfigurację NDK dla tego modułu"
    group = "help"
    
    doLast {
        println("""
            |
            |╔══════════════════════════════════════════════════════════════════╗
            |║                    KONFIGURACJA NDK                              ║
            |╠══════════════════════════════════════════════════════════════════╣
            |║ NDK Version:    ${android.ndkVersion}
            |║ CMake Version:  ${tools.versions.cmake.get()}
            |║ Min SDK:        ${android.defaultConfig.minSdk}
            |║ Target ABI:     ${android.defaultConfig.ndk.abiFilters}
            |║ CMakeLists:     ${android.externalNativeBuild.cmake.path}
            |╚══════════════════════════════════════════════════════════════════╝
            |
            |📂 Struktura natywnego kodu:
            |   src/main/rust/
            |   ├── CMakeLists.txt      ← Punkt wejścia dla CMake
            |   ├── Cargo.toml          ← Manifest projektu Rust
            |   ├── Cargo.lock          ← Zablokowane wersje zależności
            |   └── src/
            |       ├── lib.rs          ← Główny plik Rust
            |       └── lib.c           ← Pusty shim C (wymagany przez CMake)
            |
        """.trimMargin())
    }
}

// ============================================================================
// DEPENDENCIES - zależności modułu
// ============================================================================
dependencies {
    // Ten moduł nie ma dodatkowych zależności
    // Kotlin stdlib jest dodany automatycznie przez plugin kotlin-android
}


// ============================================================================
// ============================================================================
// 
//               ALTERNATYWNA KONFIGURACJA: MOZILLA RUST-ANDROID-GRADLE
// 
// ============================================================================
// ============================================================================
/*
 * Jeśli wolisz użyć wtyczki Mozilla zamiast CMake, ZAKOMENTUJ cały blok
 * externalNativeBuild {} powyżej i ODKOMENTUJ poniższy blok cargo {}
 * 
 * RÓŻNICE MIĘDZY PODEJŚCIAMI:
 * ┌────────────────────────┬──────────────────────────────────────────────────┐
 * │ CMake + Cargo          │ Mozilla rust-android-gradle                      │
 * ├────────────────────────┼──────────────────────────────────────────────────┤
 * │ ✅ Pełna kontrola      │ ✅ Prostsze w konfiguracji                       │
 * │ ✅ Używane przez       │ ✅ Automatyczne zarządzanie targetami           │
 * │    oficjalny FlorisBoard│ ✅ Wbudowana obsługa JNI                       │
 * │ ❌ Więcej boilerplate  │ ❌ Mniej elastyczne                             │
 * │ ❌ Wymaga znajomości   │ ❌ Dodatkowa zależność zewnętrzna               │
 * │    CMake               │                                                  │
 * └────────────────────────┴──────────────────────────────────────────────────┘
 */

/*
// KROK 1: Dodaj plugin w pliku settings.gradle.kts:
// pluginManagement {
//     plugins {
//         id("org.mozilla.rust-android-gradle.rust-android") version "0.9.4"
//     }
// }

// KROK 2: Odkomentuj ten blok:
cargo {
    // -------------------------------------------------------------------------
    // PODSTAWOWA KONFIGURACJA
    // -------------------------------------------------------------------------
    
    // module = katalog zawierający główny Cargo.toml
    // Ścieżka względna do katalogu modułu Gradle
    module = "./src/main/rust"
    
    // libname = nazwa biblioteki (bez prefiksu lib i sufiksu .so)
    // Musi odpowiadać: [lib] name = "..." w Cargo.toml
    libname = "rust_core"
    
    // targets = lista architektur do kompilacji
    // Format: lista nazw targetów Rust
    targets = listOf(
        "arm64",    // → aarch64-linux-android (arm64-v8a)
        "x86_64"    // → x86_64-linux-android (x86_64)
        
        // Opcjonalnie:
        // "arm",    // → armv7-linux-androideabi (armeabi-v7a)
        // "x86",    // → i686-linux-android (x86)
    )
    
    // -------------------------------------------------------------------------
    // KONFIGURACJA PROFILU KOMPILACJI
    // -------------------------------------------------------------------------
    
    // profile = "debug" lub "release"
    // "release" włącza optymalizacje: -O3, LTO, strip symbols
    profile = "release"
    
    // verbose = wyświetl szczegółowe logi cargo
    verbose = true
    
    // -------------------------------------------------------------------------
    // MAPOWANIE BUILD TYPES GRADLE → PROFILE CARGO
    // -------------------------------------------------------------------------
    // Domyślnie: debug → debug, release → release
    // Możesz to zmienić:
    // 
    // apiLevel = 24  // Minimalne API dla wszystkich targetów
    
    // -------------------------------------------------------------------------
    // ZMIENNE ŚRODOWISKOWE DLA CARGO
    // -------------------------------------------------------------------------
    // Przekaż dodatkowe zmienne do procesu cargo build
    // extraCargoBuildArguments = listOf("--features", "android")
    
    // -------------------------------------------------------------------------
    // PYTHON PATH (dla niektórych zależności Rust)
    // -------------------------------------------------------------------------
    // Niektóre crate'y (np. ring, openssl-sys) wymagają Pythona
    // pythonCommand = "python3"
}

// KROK 3: Skonfiguruj JNI loader w Kotlin:
// 
// // W pliku: src/main/kotlin/org/florisboard/libnative/RustCore.kt
// package org.florisboard.libnative
// 
// object RustCore {
//     init {
//         // System.loadLibrary ładuje librust_core.so
//         // Android szuka w: lib/<abi>/librust_core.so wewnątrz APK
//         System.loadLibrary("rust_core")
//     }
//     
//     // Zewnętrzna funkcja implementowana w Rust
//     external fun processGesture(data: Int): Int
// }
//
// // W pliku Rust: src/main/rust/src/lib.rs
// use jni::JNIEnv;
// use jni::objects::JClass;
// use jni::sys::jint;
// 
// #[no_mangle]
// pub extern "system" fn Java_org_florisboard_libnative_RustCore_processGesture(
//     _env: JNIEnv,
//     _class: JClass,
//     data: jint,
// ) -> jint {
//     // Twoja logika
//     data * 2
// }
*/
