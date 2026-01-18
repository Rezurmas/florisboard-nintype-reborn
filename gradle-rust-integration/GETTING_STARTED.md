# 🚀 GETTING STARTED — Przewodnik Deploymentu Nintype Reborn

> **Poziom trudności:** Średniozaawansowany  
> **Czas realizacji:** ~1 godzina (pierwsze uruchomienie)  
> **Ostatnia aktualizacja:** Styczeń 2026

Ten przewodnik przeprowadzi Cię przez cały proces: od pustego dysku do działającej aplikacji na Twoim telefonie.

---

## 📋 Spis Treści

1. [GitHub i Higiena Repozytorium](#sekcja-1-github-i-higiena-repozytorium)
2. [Przygotowanie Środowiska](#sekcja-2-przygotowanie-środowiska)
3. [Procedura Kompilacji](#sekcja-3-procedura-kompilacji)
4. [Instalacja na Telefonie](#sekcja-4-instalacja-na-telefonie)
5. [Troubleshooting](#troubleshooting)

---

## SEKCJA 1: GitHub i Higiena Repozytorium

### 1.1 Inicjalizacja Repozytorium Git

Otwórz terminal w głównym folderze projektu (`nintype reborn/`) i wykonaj:

```bash
# Wejdź do folderu projektu
cd "C:\Users\TWOJA_NAZWA\Desktop\nintype reborn"

# Zainicjalizuj repozytorium Git
git init

# Sprawdź status
git status
```

### 1.2 Plik .gitignore — KRYTYCZNIE WAŻNE

> ⚠️ **UWAGA:** Bez poprawnego `.gitignore` wrzucisz na GitHub gigabajty śmieci (folder `build/` może mieć 2+ GB) oraz **poufne dane** (ścieżki do SDK na Twoim komputerze).

Utwórz plik `.gitignore` w głównym folderze projektu z następującą zawartością:

```gitignore
# ==============================================================================
# .gitignore dla Nintype Reborn (Hybrid Rust + Android/Kotlin)
# ==============================================================================

# ==============================================================================
# ANDROID / GRADLE
# ==============================================================================

# Foldery buildów (OGROMNE, regenerowane automatycznie)
build/
.gradle/
.cxx/

# Pliki lokalne (zawierają ścieżki specyficzne dla TWOJEGO komputera)
local.properties

# Pliki podpisów (NIGDY nie wrzucaj kluczy!)
*.jks
*.keystore
keystore.properties

# Logi Gradle
gradle-app.setting
!gradle-wrapper.jar

# Pliki generowane przez Android Studio
.navigation/
captures/
.externalNativeBuild/
output.json

# ==============================================================================
# RUST / CARGO
# ==============================================================================

# Folder kompilacji Rust (regenerowany przez cargo build)
target/

# Opcjonalnie: Cargo.lock dla bibliotek (dla aplikacji binarnych zostaw!)
# Cargo.lock

# IntelliJ Rust plugin
*.rustc_info.json

# ==============================================================================
# IDE — Android Studio / IntelliJ IDEA
# ==============================================================================

# Folder konfiguracji IDE (personalne ustawienia)
.idea/

# Poza wyjątkami:
!.idea/codeStyles/
!.idea/runConfigurations/

# Pliki workspace
*.iml
*.iws

# ==============================================================================
# SYSTEM OPERACYJNY
# ==============================================================================

# Windows
Thumbs.db
ehthumbs.db
Desktop.ini
$RECYCLE.BIN/

# macOS
.DS_Store
.AppleDouble
.LSOverride
._*

# Linux
*~
.directory

# ==============================================================================
# TYMCZASOWE / CACHE
# ==============================================================================

# Logi
*.log
logs/

# Pliki tymczasowe
*.tmp
*.temp
*.swp
*.swo

# Cache NDK
.cxx/

# ==============================================================================
# BEZPIECZEŃSTWO — NIGDY NIE WRZUCAJ!
# ==============================================================================

# Klucze API, tokeny, sekrety
*.secret
*.pem
*.p12
secrets.properties
api_keys.xml

# Pliki Firebase
google-services.json
```

### 1.3 Pierwszy Commit

```bash
# Dodaj plik .gitignore
git add .gitignore

# Dodaj pozostałe pliki (respektując .gitignore)
git add .

# Sprawdź co zostanie commitowane
git status

# Pierwszy commit
git commit -m "Initial commit: Nintype Reborn gesture engine"
```

### 1.4 Podpięcie Zdalnego Repozytorium (GitHub)

1. **Utwórz repozytorium na GitHub:**
   - Idź do https://github.com/new
   - Nazwa: `nintype-reborn`
   - Opis: `Open-source gesture keyboard engine with Rust core`
   - **NIE** zaznaczaj "Add a README file" (masz już swoje)
   - Kliknij "Create repository"

2. **Podepnij zdalne repo:**

```bash
# Dodaj zdalne repozytorium (SSH - zalecane)
git remote add origin git@github.com:TWOJ_USERNAME/nintype-reborn.git

# LUB przez HTTPS (prostsze, ale wymaga logowania)
git remote add origin https://github.com/TWOJ_USERNAME/nintype-reborn.git

# Wypchnij kod na GitHub
git branch -M main
git push -u origin main
```

> 💡 **TIP:** Jeśli używasz SSH po raz pierwszy, musisz wcześniej wygenerować klucz SSH i dodać go do konta GitHub. Google: "github ssh key setup".

---

## SEKCJA 2: Przygotowanie Środowiska

### 2.1 Android Studio — Wymagane Komponenty

Otwórz Android Studio i przejdź do:  
**File → Settings → Appearance & Behavior → System Settings → Android SDK**

Przejdź do zakładki **"SDK Tools"** i upewnij się, że masz zaznaczone:

| Komponent | Wersja | Status |
|-----------|--------|--------|
| Android SDK Build-Tools | 35.0.0+ | ✅ Wymagane |
| NDK (Side by side) | 26.1.10909125+ | ✅ **KRYTYCZNE** |
| CMake | 3.22.1+ | ✅ **KRYTYCZNE** |
| Android SDK Platform-Tools | Najnowsza | ✅ Wymagane |
| Android Emulator | Opcjonalnie | ⚪ Dla testów |

> ⚠️ **UWAGA:** Bez NDK i CMake **NIE ZBUDUJESZ** biblioteki Rust. To jest #1 przyczyna błędów u nowych deweloperów!

Kliknij **"Apply"** i poczekaj na pobranie (~2-3 GB).

### 2.2 Rust Toolchain — Architektury Mobilne

Otwórz PowerShell/Terminal i wykonaj:

```powershell
# Zainstaluj Rust (jeśli nie masz)
# Windows:
irm https://sh.rustup.rs -OutFile rustup-init.exe; .\rustup-init.exe

# Sprawdź wersję
rustc --version
# Powinno pokazać: rustc 1.75.0 lub nowsze

# DODAJ ARCHITEKTURY ANDROID
rustup target add aarch64-linux-android    # ARM64 (99% telefonów 2020+)
rustup target add armv7-linux-androideabi  # ARM32 (starsze telefony)
rustup target add x86_64-linux-android     # Emulatory x64
rustup target add i686-linux-android       # Emulatory x86

# Zweryfikuj instalację
rustup target list --installed
```

Powinieneś zobaczyć wszystkie 4 targety plus `x86_64-pc-windows-msvc` (Twój desktop).

### 2.3 Plik `local.properties` — SEKRETY TWOJEGO KOMPUTERA

> 🔴 **KRYTYCZNE:** Plik `local.properties` zawiera ścieżki do SDK/NDK na **TWOIM** komputerze. Jest INNY dla każdego dewelopera. **NIGDY NIE WRZUCAJ GO NA GITHUB!**

Ten plik powinien znajdować się w głównym folderze projektu Android (np. `florisboard/local.properties`).

**Przykładowa zawartość (Windows):**

```properties
## This file is automatically generated by Android Studio.
# Do not modify this file -- YOUR CHANGES WILL BE ERASED!
#
# This file should *NOT* be checked into Version Control Systems,
# as it contains information specific to your local configuration.

sdk.dir=C\:\\Users\\TwojaName\\AppData\\Local\\Android\\Sdk
ndk.dir=C\:\\Users\\TwojaName\\AppData\\Local\\Android\\Sdk\\ndk\\26.1.10909125
```

**Jak sprawdzić swoje ścieżki?**

W Android Studio: **File → Project Structure → SDK Location**

> 💡 **TIP:** Jeśli projektu brakuje `local.properties`, Android Studio utworzy go automatycznie przy pierwszej synchronizacji Gradle.

---

## SEKCJA 3: Procedura Kompilacji (The Build Pipeline)

> 🎯 **Cel:** Zbudować plik APK, który można zainstalować na telefonie.

### Metoda A: Automatyczna (Gradle + CMake)

Jeśli wszystko jest poprawnie skonfigurowane, wystarczy:

1. Otwórz projekt w Android Studio
2. Kliknij **Build → Make Project** (lub Ctrl+F9)
3. Poczekaj ~5-10 minut na pierwszą kompilację

> ⚠️ **PROBLEM?** Jeśli Metoda A nie działa, użyj Metody B poniżej.

---

### Metoda B: Manual Override (100% Niezawodna)

Gdy automatyka zawodzi, robimy wszystko ręcznie, krok po kroku.

#### KROK 1: Zbuduj Bibliotekę Rust

Potrzebujesz narzędzia `cargo-ndk`. Zainstaluj je:

```powershell
# Zainstaluj cargo-ndk (tylko raz)
cargo install cargo-ndk
```

Teraz zbuduj bibliotekę dla wszystkich architektur:

```powershell
# Wejdź do folderu Rust
cd "C:\Users\TWOJA_NAZWA\Desktop\nintype reborn\gradle-rust-integration"

# Zbuduj dla ARM64 (99% telefonów)
cargo ndk -t arm64-v8a -o ./jniLibs build --release

# Opcjonalnie: dla ARM32 (starsze telefony)
cargo ndk -t armeabi-v7a -o ./jniLibs build --release

# Opcjonalnie: dla emulatorów
cargo ndk -t x86_64 -o ./jniLibs build --release
```

Po wykonaniu powinieneś mieć strukturę:

```
gradle-rust-integration/
└── jniLibs/
    ├── arm64-v8a/
    │   └── libfl_native_rust.so    ← TO JEST TWOJA BIBLIOTEKA!
    ├── armeabi-v7a/
    │   └── libfl_native_rust.so
    └── x86_64/
        └── libfl_native_rust.so
```

> 🔴 **BŁĄD "cannot find -lfl_native_rust"?** Sprawdź czy plik `.so` istnieje w odpowiednim folderze `jniLibs/arm64-v8a/`.

#### KROK 2: Synchronizacja Gradle

1. W Android Studio kliknij ikonę słonia z niebieską strzałką:  
   **🔄 "Sync Project with Gradle Files"** (lub File → Sync Project...)

2. Poczekaj aż pasek postępu zniknie (może potrwać 1-3 minuty)

3. Sprawdź panel "Build" na dole — powinno być `BUILD SUCCESSFUL`

> 🔴 **BŁĄD "NDK not configured"?** Sprawdź Sekcję 2.1 i 2.3.

#### KROK 3: Zbuduj APK

1. W menu Android Studio: **Build → Build Bundle(s) / APK(s) → Build APK(s)**

2. Poczekaj na kompilację (2-5 minut)

3. Po zakończeniu pojawi się popup "Build completed". Kliknij **"locate"**.

**Lokalizacja pliku APK:**

```
florisboard/app/build/outputs/apk/debug/app-debug.apk
```

> 💡 **TIP:** Dla wersji release (optymalizowanej) użyj: **Build → Generate Signed Bundle / APK...**

---

## SEKCJA 4: Instalacja na Telefonie

### 4.1 Włączenie Opcji Programistycznych

> Na telefonie z Androidem:

1. **Ustawienia → Informacje o telefonie**
2. Znajdź **"Numer kompilacji"** (może być w "Informacje o oprogramowaniu")
3. **Stuknij 7 razy** w "Numer kompilacji"
4. Pojawi się komunikat: *"Jesteś teraz programistą!"*

### 4.2 Włączenie Debugowania USB

1. **Ustawienia → Opcje programistyczne** (nowa pozycja!)
2. Włącz przełącznik **"Opcje programistyczne"** u góry
3. Przewiń do sekcji "Debugowanie"
4. Włącz **"Debugowanie USB"**
5. Potwierdź ostrzeżenie

### 4.3 Podłączenie Telefonu do Komputera

1. Podłącz telefon kablem USB do komputera
2. Na telefonie pojawi się popup: **"Zezwolić na debugowanie USB?"**
3. Zaznacz **"Zawsze zezwalaj z tego komputera"**
4. Kliknij **"Zezwól"**

### 4.4 Uruchomienie na Telefonie

1. W Android Studio, na górnym pasku, kliknij dropdown obok zielonego przycisku Play:

   ```
   [▼ app] [▼ Samsung SM-G990B (API 34)] [▶]
   ```

2. Wybierz swój telefon z listy

3. Kliknij zielony przycisk **▶ Run 'app'** (lub Shift+F10)

4. Poczekaj na instalację (~30 sekund)

5. Aplikacja uruchomi się automatycznie na telefonie!

---

## Troubleshooting

### ❌ Telefon pokazuje się jako "Unauthorized"

**Rozwiązanie:**
1. Odłącz kabel USB
2. Na telefonie: **Ustawienia → Opcje programistyczne → Anuluj autoryzacje debugowania USB**
3. Podłącz ponownie kabel
4. Zaakceptuj nowy popup autoryzacji

### ❌ Android Studio nie widzi telefonu

**Sprawdź kolejno:**
1. Czy kabel USB obsługuje transfer danych (nie tylko ładowanie)?
2. Czy sterowniki USB są zainstalowane? (Samsung: Samsung USB Driver, inne: Universal ADB Driver)
3. W PowerShell wykonaj:
   ```powershell
   adb devices
   ```
   Powinno pokazać:
   ```
   List of devices attached
   XXXXXXXX    device
   ```

### ❌ Błąd "INSTALL_FAILED_USER_RESTRICTED"

**Rozwiązanie (Xiaomi/MIUI):**
1. **Ustawienia → Opcje programistyczne**
2. Włącz **"Instaluj przez USB"**
3. Włącz **"Debugowanie USB (Ustawienia zabezpieczeń)"**

### ❌ Błąd kompilacji "cannot find -landroid-log"

**Rozwiązanie:**
Upewnij się, że NDK jest poprawnie zainstalowane (Sekcja 2.1) i ścieżka jest w `local.properties`.

### ❌ Aplikacja crashuje przy starcie

**Diagnostyka:**
1. W Android Studio: **View → Tool Windows → Logcat**
2. Filtruj po: `tag:AndroidRuntime level:error`
3. Szukaj czerwonego tekstu z "FATAL EXCEPTION"
4. Skopiuj stack trace i wklej do ChatGPT / Issues na GitHubie

---

## 🎉 Gratulacje!

Jeśli dotarłeś tutaj i masz działającą aplikację na telefonie — **jesteś oficjalnie kontrybutorem Nintype Reborn!**

Następne kroki:
- [ ] Przeczytaj `KALMAN_FILTER.md` aby zrozumieć algorytmy
- [ ] Uruchom testy: `cargo test`
- [ ] Stwórz swój pierwszy Pull Request!

---

*Dokument przygotowany przez Lead DevOps Team · Nintype Reborn Project*
