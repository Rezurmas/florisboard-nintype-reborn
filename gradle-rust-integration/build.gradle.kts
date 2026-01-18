/*
 * ============================================================================
 * PROJECT-LEVEL build.gradle.kts - Konfiguracja głównego projektu
 * ============================================================================
 * 
 * TEN PLIK ZNAJDUJE SIĘ W KATALOGU GŁÓWNYM PROJEKTU (obok settings.gradle.kts)
 * 
 * Odpowiada za:
 * - Deklarację wszystkich pluginów używanych w projekcie
 * - Konfigurację repozytoriów pluginów
 * - Globalne ustawienia budowania
 * 
 * WAŻNE DLA JUNIOR DEVELOPERA:
 * -----------------------------
 * Gradle działa w dwóch fazach:
 * 1. CONFIGURATION PHASE - parsuje pliki build.gradle.kts, rozwiązuje zależności
 * 2. EXECUTION PHASE - wykonuje zadania (tasks) w odpowiedniej kolejności
 * 
 * Pluginy zadeklarowane tutaj z "apply false" są dostępne dla modułów,
 * ale nie są automatycznie stosowane - każdy moduł sam decyduje które użyć.
 */

// ============================================================================
// SEKCJA PLUGINS - Deklaracja wtyczek na poziomie projektu
// ============================================================================
plugins {
    // --- ANDROID GRADLE PLUGIN (AGP) ---
    // Wtyczka do budowania aplikacji Android
    // "apply false" = nie stosuj tutaj, tylko udostępnij dla modułów potomnych
    alias(libs.plugins.agp.application) apply false
    
    // Wtyczka do budowania bibliotek Android (AAR)
    alias(libs.plugins.agp.library) apply false
    
    // --- KOTLIN ---
    // Kompilator Kotlin dla Androida
    alias(libs.plugins.kotlin.android) apply false
    
    // Wsparcie dla Jetpack Compose
    alias(libs.plugins.kotlin.plugin.compose) apply false
    
    // Serializacja Kotlin (JSON, Protobuf, etc.)
    alias(libs.plugins.kotlin.serialization) apply false
    
    // --- MOZILLA RUST-ANDROID-GRADLE (OPCJONALNIE) ---
    // UWAGA: Jeśli chcesz użyć wtyczki Mozilla zamiast ręcznego CMake:
    // 1. Odkomentuj poniższą linię
    // 2. Dodaj do libs.versions.toml:
    //    [plugins]
    //    rust-android = { id = "org.mozilla.rust-android-gradle.rust-android", version = "0.9.4" }
    // 
    // alias(libs.plugins.rust.android) apply false
}

// ============================================================================
// SEKCJA ALLPROJECTS - Konfiguracja wspólna dla wszystkich modułów
// ============================================================================
/*
 * JAK GRADLE KOMUNIKUJE SIĘ Z NDK:
 * ================================
 * 
 * 1. Android Gradle Plugin (AGP) wykrywa blok "externalNativeBuild" w module
 * 
 * 2. AGP uruchamia CMake lub ndk-build z odpowiednimi zmiennymi:
 *    - ANDROID_ABI = "arm64-v8a" lub "x86_64" (architektura docelowa)
 *    - ANDROID_NDK = ścieżka do NDK (np. ~/Android/Sdk/ndk/26.1.10909125)
 *    - CMAKE_TOOLCHAIN_FILE = plik konfiguracji cross-kompilacji
 *    - CMAKE_ANDROID_API = minimalny poziom API (np. 24)
 * 
 * 3. CMake/ndk-build kompiluje kod C/C++/Rust do biblioteki .so
 * 
 * 4. AGP pakuje .so do APK w katalogu lib/<abi>/
 * 
 * STRUKTURA APK z natywnym kodem:
 * ├── lib/
 * │   ├── arm64-v8a/
 * │   │   └── libfl_native.so    ← dla urządzeń ARM 64-bit
 * │   └── x86_64/
 * │       └── libfl_native.so    ← dla emulatorów x86_64
 */

// ============================================================================
// ZADANIA POMOCNICZE
// ============================================================================

/**
 * Zadanie czyszczące artefakty Rust
 * Uruchom: ./gradlew cleanRustArtifacts
 */
tasks.register("cleanRustArtifacts") {
    // Opis widoczny w: ./gradlew tasks --all
    description = "Czyści skompilowane artefakty Rust (target/)"
    group = "cleanup"
    
    doLast {
        // Lista katalogów do usunięcia
        val rustTargetDirs = listOf(
            "lib/native/src/main/rust/target",
            "lib/rust_core/src/main/rust/target"
        )
        
        rustTargetDirs.forEach { dir ->
            val targetDir = file(dir)
            if (targetDir.exists()) {
                println("🗑️  Usuwam: $dir")
                targetDir.deleteRecursively()
            }
        }
    }
}

/**
 * Zadanie weryfikujące instalację toolchaina Rust
 * Uruchom: ./gradlew checkRustToolchain
 */
tasks.register("checkRustToolchain") {
    description = "Sprawdza czy Rust toolchain jest poprawnie zainstalowany"
    group = "verification"
    
    doLast {
        // Sprawdź czy rustup jest dostępny
        val rustupResult = exec {
            commandLine("rustup", "--version")
            isIgnoreExitValue = true
        }
        
        if (rustupResult.exitValue != 0) {
            throw GradleException("""
                ❌ Rust toolchain nie znaleziony!
                
                Zainstaluj Rust:
                  Windows: irm https://sh.rustup.rs -OutFile rustup-init.exe; .\rustup-init.exe
                  Linux/Mac: curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
                
                Po instalacji zrestartuj terminal i uruchom ponownie.
            """.trimIndent())
        }
        
        // Wyświetl zainstalowane targety
        println("✅ Rust toolchain znaleziony!")
        exec {
            commandLine("rustup", "target", "list", "--installed")
        }
    }
}
