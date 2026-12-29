# Autorzy i licencje

Kod Betterer Player jest udostępniony na warunkach [GNU GPL 3.0](LICENSE). Poniższe składniki zachowują własne licencje. Betterer Player jest niezależnym projektem i nie jest oficjalnym wydaniem VideoLAN.

## Interfejs

- [VLC Redesign](https://www.figma.com/community/file/1691465999134370980/vlc-redesign) autorstwa **Juxtopposed**, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). [Identyfikatory oryginalnych ikon](assets/nodes.json) odpowiadają eksportom z Figmy. Adaptacja obejmuje polskie teksty, skalowanie, kolory, układ dla małych okien, stany elementów sterujących i dodatkowe widoki.
- [Inter](https://github.com/rsms/inter) autorstwa Rasmusa Anderssona i współtwórców. Dołączona odmiana Regular korzysta z [SIL Open Font License 1.1](licenses/OFL-Inter.txt).
- Symbole systemowe wyświetla Windows. Aplikacja nie zawiera plików czcionek systemowych.

## ShockGlass

- [Geometria i animacja soczewki](src/lens.h) to przeniesienie do C++ mechanizmu z projektu Shock (GPL 3.0), opartego na [Impulse](https://github.com/tweak-for-me/impulse). Oryginał w języku Rust znajduje się w `crates/shell/src/ui/reveal/lens.rs` i `reveal.rs`. Adaptacja obsługuje okna wirtualne, skalowanie DPI, zmianę kierunku animacji i regulację siły efektu.
- [Shader przejścia](shockglass/morph.hlsl) pochodzi z renderera D3D11 w wersji GPUI dołączonej do tweak-ui. Kod shadera pozostał bez zmian. [Warstwa integracji](shockglass/shaders.hlsl) dostosowuje transformację wierzchołków i próbnik do Betterer Player. Zobacz licencje [tweak-ui, MIT](licenses/tweak-ui-MIT.txt) oraz [GPUI, Apache 2.0](licenses/gpui-APACHE.txt).

## Odtwarzanie

[Publiczne nagłówki libVLC 3.0.24](https://github.com/videolan/vlc/tree/3.0.24/include/vlc) w katalogu `vendor/vlc` pochodzą z projektu VideoLAN i są udostępnione na [LGPL 2.1 lub nowszej](licenses/libvlc-LGPL.txt). Program dynamicznie wczytuje bibliotekę z instalacji VLC użytkownika. Biblioteki DLL i wtyczki VLC nie są dołączone.

## Materiał demonstracyjny

Krajobrazy, ruch na wodzie i przykładowe napisy w podglądzie pochodzą z [generatora plików testowych](tests/make_media.py). Podglądy interfejsu pochodzą z renderera programu.
