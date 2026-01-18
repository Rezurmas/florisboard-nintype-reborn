// ============================================================================
// lib.c - Pusty plik C wymagany przez CMake
// ============================================================================
//
// CMake's add_library() wymaga przynajmniej jednego pliku źródłowego.
// Ten plik jest pusty - cały właściwy kod jest w Rust (lib.rs).
//
// Podczas linkowania:
// 1. lib.c kompiluje się do pustego obiektu (.o)
// 2. libfl_native_rust.a (Rust) jest linkowana
// 3. Wynik to libfl_native.so z kodem Rust
//
// ============================================================================

// Pusty - nic tu nie ma, i tak ma być!
