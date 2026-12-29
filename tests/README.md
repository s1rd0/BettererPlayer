# Testy Betterer Player

Do testów potrzebne są VLC 3.0 x64 w standardowej lokalizacji, narzędzia opisane w [README](../README.md) oraz Python 3 z NumPy i FFmpeg. Poniższe polecenia uruchom w katalogu głównym repozytorium.

```powershell
py -m pip install --target ./build/python numpy imageio-ffmpeg
./tests/run.ps1
```

Skrypt generuje własne klipy bez dźwięku, dwa pliki SRT i film MKV z rozdziałami. Uruchamia testy interfejsu, ukrytego okna Win32 i libVLC. Sprawdza też ponowne odtworzenie wyników konwersji do MP4, MP3 i WAV. Wyniki, pliki tymczasowe i obrazy z renderera trafiają do `build/tests-*`. Profil użytkownika pozostaje oddzielony od testów.

- `-Stress` dodaje próbki wideo 1080p60 i 4K.
- `-Warp` sprawdza programowy renderer Direct3D.
- `-Preview` zapisuje demonstrację interfejsu do `build/preview/`.
- `-Toolchain` przyjmuje ścieżkę do własnego skryptu konfigurującego środowisko MSVC x64.

Program diagnostyczny `build/BettererPlayer-checks.exe` i program użytkowy `dist/BettererPlayer.exe` powstają osobno. Testy nie wymagają kamery, płyty ani kont internetowych.
