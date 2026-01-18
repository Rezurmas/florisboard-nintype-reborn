# Przewodnik Android Studio - Krok po Kroku

## CZĘŚĆ 1: Otwieranie Projektu FlorisBoard

### Krok 1: Pobierz FlorisBoard
```
1. Otwórz przeglądarkę
2. Idź do: https://github.com/florisboard/florisboard
3. Kliknij zielony przycisk "Code" → "Download ZIP"
4. Rozpakuj do: C:\Users\rezurmas\Desktop\florisboard-main
```

### Krok 2: Otwórz Android Studio
```
1. Uruchom Android Studio
2. Wybierz: "Open" (NIE "New Project")
3. Nawiguj do: C:\Users\rezurmas\Desktop\florisboard-main
4. Kliknij "OK"
5. Poczekaj na synchronizację Gradle (może potrwać 5-10 minut)
```

---

## CZĘŚĆ 2: Instalacja NDK i CMake

### Krok 3: Otwórz SDK Manager
```
Menu: File → Settings (lub Ctrl+Alt+S)
        ↓
W lewym panelu: Appearance & Behavior → System Settings → Android SDK
        ↓
Zakładka: "SDK Tools"
```

### Krok 4: Zainstaluj wymagane narzędzia
```
Zaznacz checkboxy przy:

☑️ NDK (Side by side)
   └── Kliknij "Show Package Details"
   └── Zaznacz: 26.1.10909125 (lub nowszy)

☑️ CMake
   └── Kliknij "Show Package Details"  
   └── Zaznacz: 3.22.1 (lub nowszy)

☑️ Android SDK Build-Tools
   └── Zaznacz najnowszą wersję

Kliknij: "Apply" → "OK" (pobieranie może potrwać kilka minut)
```

---

## CZĘŚĆ 3: Kopiowanie plików Rust

### Krok 5: Skopiuj pliki do FlorisBoard
```
ŹRÓDŁO: C:\Users\rezurmas\Desktop\nintype reborn\gradle-rust-integration\

DOCELOWO skopiuj:

rust_core\           →  florisboard-main\lib\native\src\main\rust\rust_core\
src\lib.rs           →  florisboard-main\lib\native\src\main\rust\src\lib.rs (NADPISZ)
NativeCore.kt        →  florisboard-main\lib\native\src\main\kotlin\org\florisboard\libnative\NativeCore.kt
```

### Krok 6: Zaktualizuj Cargo.toml FlorisBoard
```
Otwórz: florisboard-main\lib\native\src\main\rust\Cargo.toml

Dodaj w sekcji [dependencies]:

rust_core = { path = "./rust_core" }
log = "0.4"
```

---

## CZĘŚĆ 4: Synchronizacja i Build

### Krok 7: Synchronizuj Gradle
```
W Android Studio:

1. Kliknij ikonę słonia z niebieską strzałką (Sync Project with Gradle Files)
   LUB
   Menu: File → Sync Project with Gradle Files

2. Poczekaj aż pasek postępu zniknie (dół ekranu)
```

### Krok 8: Zbuduj projekt
```
Menu: Build → Make Project (lub Ctrl+F9)

Obserwuj okno "Build" na dole:
- Zielony znacznik ✓ = sukces
- Czerwony X = błąd (czytaj komunikaty)
```

### Krok 9: (Opcjonalnie) Uruchom na emulatorze
```
1. Menu: Tools → Device Manager
2. Kliknij "Create Device"
3. Wybierz: Pixel 6 (lub inny)
4. Wybierz system: API 34 (Android 14)
5. Kliknij "Finish"
6. Uruchom emulator (przycisk Play ▶️)
7. Kliknij zielony przycisk Run ▶️ w Android Studio
```

---

## ROZWIĄZYWANIE PROBLEMÓW

### Problem: "NDK not found"
```
Rozwiązanie:
1. File → Settings → Android SDK → SDK Tools
2. Zaznacz "NDK (Side by side)"
3. Apply
```

### Problem: "CMake not found"
```
Rozwiązanie:
1. File → Settings → Android SDK → SDK Tools
2. Zaznacz "CMake"
3. Apply
```

### Problem: "Rust toolchain not found"
```
Rozwiązanie:
1. Otwórz PowerShell
2. Uruchom: rustup --version
3. Jeśli nie działa, uruchom install-rust.ps1 ponownie
4. Zrestartuj Android Studio
```

### Problem: "cargo: command not found" w Build
```
Rozwiązanie:
1. Upewnij się że Rust jest w PATH
2. Zrestartuj Android Studio (całkowicie zamknij i otwórz)
3. Sprawdź: File → Settings → Build → Gradle → Gradle JDK
   Powinno być: "Embedded JDK" lub "17"
```

### Problem: Błędy linkowania (.so)
```
Rozwiązanie:
1. Build → Clean Project
2. Build → Rebuild Project
3. Usuń folder: florisboard-main\lib\native\src\main\rust\target
4. Zbuduj ponownie
```

---

## WERYFIKACJA SUKCESU

Po udanym buildzie zobaczysz:

```
BUILD SUCCESSFUL in Xm XXs

W folderze:
florisboard-main\app\build\intermediates\merged_native_libs\debug\out\lib\

Powinny być:
├── arm64-v8a\
│   └── libfl_native.so
└── x86_64\
    └── libfl_native.so
```

---

## SKRÓTY KLAWISZOWE

| Akcja | Skrót |
|-------|-------|
| Sync Gradle | Ctrl+Shift+O |
| Build | Ctrl+F9 |
| Run | Shift+F10 |
| Clean | (Menu: Build → Clean) |
| Settings | Ctrl+Alt+S |
| Find File | Ctrl+Shift+N |
| Search Everywhere | Double Shift |
