# Credits and licenses

Betterer Player is an independent project distributed under the [GNU General Public License, version 3](LICENSE). The components listed here retain their own licenses. The project is unaffiliated with VideoLAN.

## Interface

- **Juxtopposed** created [VLC Redesign](https://www.figma.com/community/file/1691465999134370980/vlc-redesign), licensed under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). The [icon list](assets/nodes.json) maps exports to their Figma nodes. Changes include English and Polish controls, scaling, color choices, compact layouts, interaction states and additional views.
- The [headphone cat](assets/brand/betterer.svg) is original vector artwork for Betterer Player. Windows and the player use ten transparent PNG sizes rendered from the same SVG. The [full illustration](assets/brand/mascot.svg) adapts the seated pose from the original interface and is rendered directly by Direct2D.
- [Inter](https://github.com/rsms/inter) by Rasmus Andersson and contributors. The bundled Regular font uses the [SIL Open Font License 1.1](licenses/OFL-Inter.txt).
- Windows supplies system symbols at runtime. The package contains no Windows font files.

## ShockGlass

- The [lens geometry and animation](src/render/lens.rs) adapt the original Rust transitions from Shock (GPL 3.0), based on [Impulse](https://github.com/tweak-for-me/impulse). The original Rust implementation is in `crates/shell/src/ui/reveal/lens.rs` and `reveal.rs`. Betterer Player supports in-app panels, DPI scaling, reversible transitions and adjustable refraction.
- The [transition shader](shockglass/morph.hlsl) is unchanged from the Direct3D 11 renderer in the GPUI version bundled with tweak-ui. The [integration layer](shockglass/shaders.hlsl) adapts the vertex transform and sampler. See the licenses for [tweak-ui, MIT](licenses/tweak-ui-MIT.txt) and [GPUI, Apache 2.0](licenses/gpui-APACHE.txt).

## Rust

[Cargo.lock](Cargo.lock) records the dependency versions. The [crate notices](licenses/rust-dependencies.txt) are collected from local Cargo packages by [tools/notices.ps1](tools/notices.ps1). Both the EXE and the ZIP include the Rust standard library copyright notices when supplied with the toolchain.

## VideoLAN

The [Rust bindings](src/engine/api.rs) use the [public libVLC 3.0.24 API](https://github.com/videolan/vlc/tree/3.0.24/include/vlc) and dynamically load the playback libraries. See the [GNU Lesser General Public License 2.1 or later](licenses/libvlc-LGPL.txt).

[The runtime builder](tools/runtime.ps1) extracts unmodified libraries, playback and conversion plugins and supporting files from the [official Windows x64 distribution](https://download.videolan.org/pub/videolan/vlc/3.0.24/win64/vlc-3.0.24-win64.zip). It uses VideoLAN's cache generator to build an index for the included modules. The [packager](tools/embed.rs) compresses each file into the EXE. The player extracts VideoLAN's `COPYING.txt`, `AUTHORS.txt`, `THANKS.txt` and `README.txt` alongside the libraries under `%LOCALAPPDATA%\BettererPlayer\engines`. The optional ZIP also includes these files in `licenses/videolan`. The individual modules and dependencies retain their respective licenses.

The [Rust source](https://github.com/s1rd0/BettererPlayer/tree/rust) includes the build and packaging scripts. The packaging script places `vlc-3.0.24.tar.xz` beside the ZIP. VideoLAN hosts the [VLC source archive](https://download.videolan.org/pub/videolan/vlc/3.0.24/vlc-3.0.24.tar.xz) and [dependency sources](https://download.videolan.org/pub/contrib/). The VLC source tree contains build instructions, patches and dependency recipes in `contrib/src`. You can point the player at a replacement libVLC 3.0 x64 build and matching plugins using `--vlc-dir "C:\path\to\runtime"`.

## Demo

The [test media generator](tests/make_media.py) creates the original landscapes, moving water and sample subtitles. All interface screenshots and the walkthrough come from the player renderer.
