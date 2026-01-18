/*
 * ============================================================================
 * CMakeLists.txt - Konfiguracja cross-kompilacji Rust dla Android
 * ============================================================================
 * 
 * TEN PLIK ZNAJDUJE SIĘ W: lib/native/src/main/rust/CMakeLists.txt
 * 
 * PRZEPŁYW WYKONANIA:
 * ==================
 * 
 *   Gradle → AGP → CMake → Cargo → libfl_native.so
 * 
 * CMake jest tu używany jako "orchestrator" - sam nie kompiluje Rust,
 * ale wywołuje Cargo z odpowiednimi parametrami cross-kompilacji.
 * 
 * ============================================================================
 * JAK CMAKE KOMUNIKUJE SIĘ Z NDK:
 * ============================================================================
 * 
 * Gdy AGP uruchamia CMake, przekazuje mu specjalny plik toolchain:
 *   -DCMAKE_TOOLCHAIN_FILE=<ndk>/build/cmake/android.toolchain.cmake
 * 
 * Ten plik ustawia:
 *   CMAKE_C_COMPILER     = <ndk>/toolchains/llvm/prebuilt/<host>/bin/clang
 *   CMAKE_CXX_COMPILER   = <ndk>/toolchains/llvm/prebuilt/<host>/bin/clang++
 *   CMAKE_ANDROID_NDK    = ścieżka do NDK
 *   CMAKE_ANDROID_ABI    = np. "arm64-v8a"
 *   
 * Dzięki temu CMake wie jak kompilować kod na Android.
 */

# ============================================================================
# WYMAGANIA CMAKE
# ============================================================================
# Minimalna wersja CMake wymagana przez ten projekt
# 3.22 jest wymagane dla niektórych funkcji Android toolchain
cmake_minimum_required(VERSION 3.22)

# Nazwa projektu - używana do generowania nazw niektórych zmiennych
project(florisboard)

# ============================================================================
# WYKRYWANIE TOOLCHAINA RUST
# ============================================================================
# 
# CMake potrzebuje znaleźć programy rustup i cargo na systemie
# Te programy są instalowane przez rustup w ~/.cargo/bin/

# Ustaw ścieżkę do katalogu domowego użytkownika
# (różna na Windows vs Linux/Mac)
if(CMAKE_HOST_WIN32)
    # Windows używa %USERPROFILE%
    set(USER_HOME "$ENV{USERPROFILE}")
else()
    # Linux/Mac używają $HOME
    set(USER_HOME "$ENV{HOME}")
endif()

# Szukaj rustup i cargo w standardowych lokalizacjach
# HINTS = preferowane ścieżki do przeszukania
find_program(RUSTUP_EXECUTABLE 
    NAMES rustup 
    HINTS "${USER_HOME}/.cargo/bin"
)
find_program(CARGO_EXECUTABLE 
    NAMES cargo 
    HINTS "${USER_HOME}/.cargo/bin"
)

# Sprawdź czy znaleziono toolchain
if(NOT RUSTUP_EXECUTABLE OR NOT CARGO_EXECUTABLE)
    # FATAL_ERROR zatrzymuje konfigurację CMake
    message(FATAL_ERROR 
        "❌ Rust toolchain nie znaleziony!\n"
        "\n"
        "Zainstaluj Rust:\n"
        "  Windows: irm https://sh.rustup.rs -OutFile rustup-init.exe; .\\rustup-init.exe\n"
        "  Linux/Mac: curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh\n"
        "\n"
        "Szukano w: ${USER_HOME}/.cargo/bin\n"
    )
else()
    # STATUS = informacja (nie błąd)
    message(STATUS "✅ Rust toolchain znaleziony: ${RUSTUP_EXECUTABLE}")
endif()

# ============================================================================
# DEFINICJA BIBLIOTEKI NATYWNEJ
# ============================================================================
# 
# add_library() tworzy target CMake (coś co może być zbudowane)
# 
# Składnia: add_library(<nazwa> <typ> <pliki źródłowe>)
#   - SHARED = biblioteka dynamiczna (.so na Linuxie, .dll na Windows)
#   - STATIC = biblioteka statyczna (.a)
#   - Pliki źródłowe = kod C/C++ do skompilowania
#
# WAŻNE: src/lib.c to pusty plik C - jest wymagany ponieważ CMake's
# add_library() wymaga przynajmniej jednego pliku źródłowego.
# Właściwy kod jest w Rust i jest linkowany później.
add_library(fl_native SHARED src/lib.c)

# ============================================================================
# MAPOWANIE ABI ANDROID → RUST TARGET
# ============================================================================
# 
# ${CMAKE_ANDROID_ARCH_ABI} jest ustawiane przez Android toolchain
# i zawiera nazwę ABI dla której aktualnie budujemy.
# 
# Musimy zmapować to na:
#   ANDROID_TARGET = nazwa kompilatora clang (np. aarch64-linux-android21-clang)
#   RUST_TARGET    = nazwa targetu Rust (np. aarch64-linux-android)
#
# TABELA MAPOWANIA:
# ┌──────────────────┬───────────────────────────┬──────────────────────────┐
# │ CMAKE_ANDROID_ABI│ ANDROID_TARGET            │ RUST_TARGET              │
# ├──────────────────┼───────────────────────────┼──────────────────────────┤
# │ armeabi-v7a      │ armv7a-linux-androideabi  │ armv7-linux-androideabi  │
# │ arm64-v8a        │ aarch64-linux-android     │ aarch64-linux-android    │
# │ x86              │ i686-linux-android        │ i686-linux-android       │
# │ x86_64           │ x86_64-linux-android      │ x86_64-linux-android     │
# └──────────────────┴───────────────────────────┴──────────────────────────┘

if(CMAKE_ANDROID_ARCH_ABI STREQUAL "armeabi-v7a")
    # ARM 32-bit (starsze telefony)
    set(ANDROID_TARGET "armv7a-linux-androideabi")
    set(RUST_TARGET "armv7-linux-androideabi")
    
elseif(CMAKE_ANDROID_ARCH_ABI STREQUAL "arm64-v8a")
    # ARM 64-bit (nowoczesne telefony) ← GŁÓWNY TARGET
    set(ANDROID_TARGET "aarch64-linux-android")
    set(RUST_TARGET "aarch64-linux-android")
    
elseif(CMAKE_ANDROID_ARCH_ABI STREQUAL "x86")
    # Intel 32-bit (stare emulatory)
    set(ANDROID_TARGET "i686-linux-android")
    set(RUST_TARGET "i686-linux-android")
    
elseif(CMAKE_ANDROID_ARCH_ABI STREQUAL "x86_64")
    # Intel/AMD 64-bit (emulatory) ← WAŻNY DLA DEVELOPMENTU
    set(ANDROID_TARGET "x86_64-linux-android")
    set(RUST_TARGET "x86_64-linux-android")
    
else()
    message(FATAL_ERROR "❌ Nieobsługiwane ABI: ${CMAKE_ANDROID_ARCH_ABI}")
endif()

message(STATUS "🎯 Target: ABI=${CMAKE_ANDROID_ARCH_ABI} → Rust=${RUST_TARGET}")

# ============================================================================
# WYKRYWANIE ŚCIEŻKI DO LLVM TOOLCHAIN
# ============================================================================
# 
# get_filename_component() wyodrębnia katalog z pełnej ścieżki
# CMAKE_C_COMPILER = pełna ścieżka do clang, np:
#   /path/to/ndk/toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android24-clang
# 
# DIRECTORY = wyodrębnij tylko katalog (bez nazwy pliku):
#   /path/to/ndk/toolchains/llvm/prebuilt/linux-x86_64/bin/
#
# Potrzebujemy tej ścieżki aby powiedzieć Cargo gdzie jest linker dla Androida.
get_filename_component(LLVM_TOOLCHAIN ${CMAKE_C_COMPILER} DIRECTORY)

message(STATUS "🔧 LLVM Toolchain: ${LLVM_TOOLCHAIN}")
message(STATUS "📦 Android API: ${CMAKE_ANDROID_API}")

# ============================================================================
# ŚCIEŻKA DO SKOMPILOWANEJ BIBLIOTEKI RUST
# ============================================================================
# 
# Cargo kompiluje Rust do katalog target/<RUST_TARGET>/<PROFILE>/
# 
# Struktura:
#   src/main/rust/
#   └── target/
#       └── aarch64-linux-android/
#           └── release/
#               └── libfl_native_rust.a    ← TUTAJ JEST WYNIK
#
# .a = biblioteka statyczna (static library)
# Będziemy ją linkować do naszego .so
set(FL_NATIVE_RUST_PATH 
    "${CMAKE_CURRENT_SOURCE_DIR}/target/${RUST_TARGET}/release/libfl_native_rust.a"
)

# ============================================================================
# CUSTOM TARGET: Instalacja Rust target
# ============================================================================
# 
# add_custom_target() tworzy zadanie które nie produkuje pliku wyjściowego
# (w przeciwieństwie do add_library / add_executable)
# 
# ALL = wykonaj to zadanie przy każdym buildzie
# COMMAND = polecenie do wykonania
#
# rustup target add <target> instaluje wsparcie dla danej architektury:
#   - Standardową bibliotekę Rust (std)
#   - Runtime biblioteki
#   - Odpowiednie nagłówki
add_custom_target(
    setup_rust_target ALL
    COMMAND ${RUSTUP_EXECUTABLE} target add ${RUST_TARGET}
    COMMENT "🦀 Instaluję Rust target: ${RUST_TARGET}"
)

# ============================================================================
# CUSTOM TARGET: Kompilacja Rust
# ============================================================================
# 
# To jest główne zadanie - kompiluje kod Rust na Android
# 
# cargo rustc = uruchom kompilator rustc przez cargo
# 
# Argumenty:
#   --release     = optymalizowany build (bez symboli debug, z LTO)
#   --locked      = użyj dokładnych wersji z Cargo.lock (reproducible build)
#   --target      = architektura docelowa (cross-compilation)
#   --            = separator: kolejne argumenty idą do rustc, nie cargo
#   -C linker=... = użyj tego linkera (clang z NDK)
#
# LINKER: ${LLVM_TOOLCHAIN}/${ANDROID_TARGET}${CMAKE_ANDROID_API}-clang
# Przykład: /ndk/bin/aarch64-linux-android24-clang
#
# DEPENDS = to zadanie zależy od setup_rust_target (musi być wykonane wcześniej)
# BYPRODUCTS = pliki które zostaną stworzone (CMake wie że może je użyć)
# WORKING_DIRECTORY = katalog w którym wykonać komendę
add_custom_target(
    fl_native_rust_build ALL
    COMMAND ${CARGO_EXECUTABLE} rustc 
        --release 
        --locked 
        --target ${RUST_TARGET} 
        -- 
        -C linker="${LLVM_TOOLCHAIN}/${ANDROID_TARGET}${CMAKE_ANDROID_API}-clang"
    DEPENDS setup_rust_target
    BYPRODUCTS ${FL_NATIVE_RUST_PATH}
    WORKING_DIRECTORY ${CMAKE_CURRENT_SOURCE_DIR}
    COMMENT "🦀 Kompiluję Rust dla ${RUST_TARGET}..."
)

# ============================================================================
# ZALEŻNOŚCI MIĘDZY TARGETAMI
# ============================================================================
# 
# add_dependencies() ustawia kolejność budowania
# 
# fl_native zależy od fl_native_rust_build, więc:
#   1. Najpierw: fl_native_rust_build (kompiluje Rust)
#   2. Potem: fl_native (linkuje do .so)
add_dependencies(fl_native fl_native_rust_build)

# ============================================================================
# LINKOWANIE
# ============================================================================
# 
# target_link_libraries() określa co linkować do fl_native
# 
# BIBLIOTEKI:
#   android = Android NDK utilities (AssetManager, etc.)
#   log     = Android logging (__android_log_print)
#
# FLAGI LINKERA (-Wl,...):
#   --whole-archive           = dołącz CAŁĄ bibliotekę .a (nie tylko użyte symbole)
#                               Bez tego, linker może pominąć funkcje JNI bo nie są
#                               wywoływane bezpośrednio z C
#   --allow-multiple-definition = pozwól na duplikaty symboli (niektóre crate'y Rust
#                               definiują te same symbole)
#   --build-id=none           = nie generuj Build ID (zmniejsza rozmiar)
#
# ${FL_NATIVE_RUST_PATH} = statyczna biblioteka Rust (.a)
target_link_libraries(fl_native
    # Biblioteki systemowe Android
    android 
    log 
    
    # Flagi linkera + biblioteka Rust
    -Wl,--whole-archive 
    -Wl,--allow-multiple-definition 
    -Wl,--build-id=none 
    ${FL_NATIVE_RUST_PATH}
)

# ============================================================================
# PODSUMOWANIE KONFIGURACJI
# ============================================================================
message(STATUS "")
message(STATUS "╔══════════════════════════════════════════════════════════════════╗")
message(STATUS "║               KONFIGURACJA RUST-ANDROID KOMPLETNA                ║")
message(STATUS "╠══════════════════════════════════════════════════════════════════╣")
message(STATUS "║ Rust Target:    ${RUST_TARGET}")
message(STATUS "║ Android ABI:    ${CMAKE_ANDROID_ARCH_ABI}")
message(STATUS "║ Android API:    ${CMAKE_ANDROID_API}")
message(STATUS "║ Cargo Path:     ${CARGO_EXECUTABLE}")
message(STATUS "║ Output Library: ${FL_NATIVE_RUST_PATH}")
message(STATUS "╚══════════════════════════════════════════════════════════════════╝")
message(STATUS "")
