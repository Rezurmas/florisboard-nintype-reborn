# ============================================================================
# SETUP.md - Instrukcja instalacji środowiska Rust dla Android
# ============================================================================
#
# Ten dokument przeprowadzi Cię przez instalację wszystkich wymaganych
# narzędzi do kompilacji kodu Rust na Android.
#
# ============================================================================

## Wymagania wstępne

1. **Android Studio** z zainstalowanymi:
   - Android SDK
   - Android NDK (26.1.10909125 lub nowszy)
   - CMake (3.22.1 lub nowszy)

2. **Rust Toolchain** (rustup, cargo, rustc)

---

## Krok 1: Instalacja Rust

### Windows (PowerShell jako Administrator)

```powershell
# Pobierz i uruchom instalator rustup
Invoke-WebRequest -Uri https://win.rustup.rs/x86_64 -OutFile rustup-init.exe
.\rustup-init.exe -y

# Dodaj do PATH (jeśli nie zrobione automatycznie)
$env:Path += ";$env:USERPROFILE\.cargo\bin"

# Zweryfikuj instalację
rustc --version
cargo --version
```

### Linux/macOS

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
source $HOME/.cargo/env

rustc --version
cargo --version
```

---

## Krok 2: Instalacja Android Targets

Rust potrzebuje specjalnych "targetów" do cross-kompilacji na Android:

```powershell
# ARM 64-bit (nowoczesne telefony)
rustup target add aarch64-linux-android

# x86_64 (emulatory Android Studio)
rustup target add x86_64-linux-android

# Opcjonalnie: ARM 32-bit (starsze urządzenia)
rustup target add armv7-linux-androideabi

# Opcjonalnie: x86 32-bit (stare emulatory)
rustup target add i686-linux-android
```

Weryfikacja:

```powershell
rustup target list --installed
```

Powinieneś zobaczyć:
```
aarch64-linux-android
x86_64-linux-android
```

---

## Krok 3: Konfiguracja zmiennych środowiskowych

### Windows

Ustaw w System → Zmienne środowiskowe:

```
ANDROID_HOME = C:\Users\<user>\AppData\Local\Android\Sdk
ANDROID_NDK_HOME = %ANDROID_HOME%\ndk\26.1.10909125
```

Lub w PowerShell:

```powershell
[Environment]::SetEnvironmentVariable("ANDROID_HOME", "$env:LOCALAPPDATA\Android\Sdk", "User")
[Environment]::SetEnvironmentVariable("ANDROID_NDK_HOME", "$env:ANDROID_HOME\ndk\26.1.10909125", "User")
```

### Linux/macOS

Dodaj do `~/.bashrc` lub `~/.zshrc`:

```bash
export ANDROID_HOME=$HOME/Android/Sdk
export ANDROID_NDK_HOME=$ANDROID_HOME/ndk/26.1.10909125
export PATH=$PATH:$ANDROID_HOME/platform-tools
```

---

## Krok 4: Weryfikacja kompilacji Rust

```powershell
cd "c:\Users\rezurmas\Desktop\nintype reborn\gradle-rust-integration"

# Sprawdź czy kod kompiluje się (bez budowania)
cargo check

# Uruchom testy jednostkowe
cargo test

# Zbuduj wersję debug
cargo build
```

---

## Krok 5: Test cross-kompilacji na Android

```powershell
# Ustaw ścieżkę do NDK toolchain
$env:CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER = "$env:ANDROID_NDK_HOME\toolchains\llvm\prebuilt\windows-x86_64\bin\aarch64-linux-android24-clang.cmd"

# Kompiluj dla ARM64
cargo build --target aarch64-linux-android --release

# Sprawdź wynik
ls target\aarch64-linux-android\release\
```

---

## Rozwiązywanie problemów

### "cargo: command not found"

Rust nie jest w PATH. Uruchom:
```powershell
$env:Path += ";$env:USERPROFILE\.cargo\bin"
```

### "linker `cc` not found"

Brak linkera. Zainstaluj Visual Studio Build Tools:
https://visualstudio.microsoft.com/visual-cpp-build-tools/

### "target may not be installed"

Brak targetu Android. Uruchom:
```powershell
rustup target add aarch64-linux-android
```

### "error: failed to run custom build command"

Prawdopodobnie brak NDK. Zainstaluj przez Android Studio SDK Manager.

---

## Szybka weryfikacja całego setupu

Uruchom ten skrypt PowerShell:

```powershell
Write-Host "=== Rust Toolchain ===" -ForegroundColor Cyan
rustc --version
cargo --version

Write-Host "`n=== Android Targets ===" -ForegroundColor Cyan
rustup target list --installed | Select-String android

Write-Host "`n=== Environment ===" -ForegroundColor Cyan
Write-Host "ANDROID_HOME: $env:ANDROID_HOME"
Write-Host "ANDROID_NDK_HOME: $env:ANDROID_NDK_HOME"

Write-Host "`n=== NDK Check ===" -ForegroundColor Cyan
if (Test-Path "$env:ANDROID_NDK_HOME\ndk-build.cmd") {
    Write-Host "NDK OK" -ForegroundColor Green
} else {
    Write-Host "NDK NOT FOUND" -ForegroundColor Red
}
```
