# Betterer Player

Odtwarzacz dla Windows x64 z polskim interfejsem na silniku **libVLC**. Ma własną bibliotekę z miniaturami, kolejkę, wybór napisów i animacje ShockGlass. Działa obok VLC i zachowuje jego ustawienia.

![Biblioteka Betterer Player z miniodtwarzaczem](docs/Biblioteka.png)

## Uruchomienie

Zainstaluj [VLC 3.0 x64](https://www.videolan.org/vlc/download-windows.html). Do kompilacji potrzebujesz PowerShell 7, MSVC z obsługą C++20 i Windows SDK. Oba polecenia wykonaj w katalogu projektu.

```powershell
./build.ps1
./dist/BettererPlayer.exe
```

Przeciągnij film do okna lub użyj `Ctrl+O`. Skrót `Ctrl+L` otwiera kolejkę, `Ctrl+P` preferencje, a `Ctrl+G` ustawienia ShockGlass. Wszystkie skróty znajdziesz pod `F1`.

[Film demonstracyjny · 16 s](docs/BettererPlayer.mp4) · [Otwieranie plików](docs/Pliki.png) · [Napisy](docs/Napisy.png) · [ShockGlass](docs/ShockGlass.png) · [Testy](tests/README.md)

Interfejs na podstawie [VLC Redesign autorstwa Juxtopposed](https://www.figma.com/community/file/1691465999134370980/vlc-redesign) ([CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)). [Licencja programu](LICENSE) · [Autorzy i licencje składników](ATTRIBUTION.md)
