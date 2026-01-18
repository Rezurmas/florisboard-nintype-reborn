# install-rust.ps1 - Skrypt instalacyjny Rust dla Windows
# ============================================================================
#
# Uruchom jako Administrator:
#   Set-ExecutionPolicy Bypass -Scope Process -Force
#   .\install-rust.ps1
#
# ============================================================================

Write-Host "==================================================================" -ForegroundColor Cyan
Write-Host "           INSTALACJA RUST DLA ANDROID DEVELOPMENT               " -ForegroundColor Cyan
Write-Host "==================================================================" -ForegroundColor Cyan

# Krok 1: Sprawdz czy Rust juz zainstalowany
Write-Host "`n[1/5] Sprawdzam istniejaca instalacje Rust..." -ForegroundColor Yellow

$cargoPath = "$env:USERPROFILE\.cargo\bin\cargo.exe"
if (Test-Path $cargoPath) {
    Write-Host "  [OK] Rust juz zainstalowany!" -ForegroundColor Green
    & $cargoPath --version
}
else {
    Write-Host "  [DL] Pobieram rustup-init.exe..." -ForegroundColor White
    
    $rustupUrl = "https://win.rustup.rs/x86_64"
    $rustupPath = "$env:TEMP\rustup-init.exe"
    
    try {
        Invoke-WebRequest -Uri $rustupUrl -OutFile $rustupPath -UseBasicParsing
        Write-Host "  [INSTALL] Instaluje Rust (to moze potrwac kilka minut)..." -ForegroundColor White
        
        # -y = non-interactive, --default-toolchain stable
        Start-Process -FilePath $rustupPath -ArgumentList "-y", "--default-toolchain", "stable" -Wait -NoNewWindow
        
        Write-Host "  [OK] Rust zainstalowany!" -ForegroundColor Green
    }
    catch {
        Write-Host "  [ERROR] Blad pobierania: $_" -ForegroundColor Red
        exit 1
    }
}

# Odswiez PATH
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"

# Krok 2: Zainstaluj targety Android
Write-Host "`n[2/5] Instaluje targety Android dla Rust..." -ForegroundColor Yellow

$targets = @(
    "aarch64-linux-android",
    "x86_64-linux-android"
)

foreach ($target in $targets) {
    Write-Host "  [ADD] rustup target add $target" -ForegroundColor Gray
    & "$env:USERPROFILE\.cargo\bin\rustup.exe" target add $target
}

Write-Host "  [OK] Targety Android zainstalowane!" -ForegroundColor Green

# Krok 3: Sprawdz Android SDK/NDK
Write-Host "`n[3/5] Sprawdzam Android SDK i NDK..." -ForegroundColor Yellow

$androidHome = $env:ANDROID_HOME
if (-not $androidHome) {
    $androidHome = "$env:LOCALAPPDATA\Android\Sdk"
}

if (Test-Path "$androidHome\platform-tools\adb.exe") {
    Write-Host "  [OK] Android SDK: $androidHome" -ForegroundColor Green
}
else {
    Write-Host "  [WARN] Android SDK nie znaleziony!" -ForegroundColor Yellow
    Write-Host "         Zainstaluj Android Studio i SDK." -ForegroundColor Gray
}

# Szukaj NDK
$ndkVersions = @("28.0.12433566", "27.2.12479018", "26.1.10909125", "25.2.9519653")
$ndkPath = $null

foreach ($ver in $ndkVersions) {
    $testPath = "$androidHome\ndk\$ver"
    if (Test-Path $testPath) {
        $ndkPath = $testPath
        break
    }
}

if ($ndkPath) {
    Write-Host "  [OK] Android NDK: $ndkPath" -ForegroundColor Green
    [Environment]::SetEnvironmentVariable("ANDROID_NDK_HOME", $ndkPath, "User")
}
else {
    Write-Host "  [WARN] Android NDK nie znaleziony!" -ForegroundColor Yellow
    Write-Host "         Zainstaluj przez: Android Studio -> SDK Manager -> SDK Tools -> NDK" -ForegroundColor Gray
}

# Krok 4: Weryfikacja
Write-Host "`n[4/5] Weryfikacja instalacji..." -ForegroundColor Yellow

Write-Host "  rustc: " -NoNewline
& "$env:USERPROFILE\.cargo\bin\rustc.exe" --version

Write-Host "  cargo: " -NoNewline
& "$env:USERPROFILE\.cargo\bin\cargo.exe" --version

Write-Host "`n  Zainstalowane targety:" -ForegroundColor Gray
& "$env:USERPROFILE\.cargo\bin\rustup.exe" target list --installed | Select-String "android"

# Krok 5: Test kompilacji
Write-Host "`n[5/5] Test kompilacji projektu..." -ForegroundColor Yellow

$projectPath = Split-Path -Parent $MyInvocation.MyCommand.Path
$cargoToml = Join-Path $projectPath "Cargo.toml"

if (Test-Path $cargoToml) {
    Push-Location $projectPath
    Write-Host "  [DIR] Katalog: $projectPath" -ForegroundColor Gray
    Write-Host "  [BUILD] cargo check..." -ForegroundColor Gray
    
    & "$env:USERPROFILE\.cargo\bin\cargo.exe" check
    
    Pop-Location
}
else {
    Write-Host "  [SKIP] Pominieto (brak Cargo.toml w biezacym katalogu)" -ForegroundColor Gray
}

# Podsumowanie
Write-Host ""
Write-Host "==================================================================" -ForegroundColor Cyan
Write-Host "                    INSTALACJA ZAKONCZONA                         " -ForegroundColor Cyan
Write-Host "==================================================================" -ForegroundColor Cyan
Write-Host ""
Write-Host "  Nastepne kroki:" -ForegroundColor White
Write-Host "  1. Zrestartuj terminal (aby odswiezyc PATH)" -ForegroundColor Gray
Write-Host "  2. Uruchom: cargo --version" -ForegroundColor Gray
Write-Host "  3. Otworz projekt w Android Studio" -ForegroundColor Gray
Write-Host "  4. Build -> Make Project (Gradle wywola CMake i Cargo)" -ForegroundColor Gray
Write-Host ""
