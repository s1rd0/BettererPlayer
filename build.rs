#[cfg(feature = "standalone")]
#[path = "tools/embed.rs"]
mod embed;

use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

fn tool(program: &str, command: &mut Command) {
    let result = command.status().unwrap_or_else(|e| {
        panic!(
            "Could not start {program}. Install the Windows SDK and use a Developer PowerShell. {e}"
        )
    });
    assert!(result.success(), "{program} failed with {result}");
}

fn main() {
    assert_eq!(
        env::var("TARGET").unwrap(),
        "x86_64-pc-windows-msvc",
        "Build with the Windows x64 MSVC target"
    );
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    #[cfg(feature = "standalone")]
    embed::pack(&out);
    for path in [
        "assets",
        "shockglass",
        "src/version.rc",
        "src/player.manifest",
    ] {
        println!("cargo:rerun-if-changed={path}");
    }
    for (stage, entry) in [("vs", "morph_vertex"), ("ps", "morph_fragment")] {
        tool(
            "fxc.exe",
            Command::new("fxc.exe")
                .args([
                    "/nologo",
                    "/T",
                    &format!("{stage}_5_0"),
                    "/E",
                    entry,
                    "/O3",
                    "/Fo",
                ])
                .arg(out.join(format!("{stage}.cso")))
                .arg("shockglass/morph.hlsl"),
        );
    }

    let mut icons = fs::read_dir("assets")
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension() == Some("png".as_ref()))
        .collect::<Vec<_>>();
    icons.sort();
    let mut index = "&[\n".to_string();
    for file in icons {
        let stem = file.file_stem().unwrap().to_str().unwrap();
        index.push_str(&format!("({stem:?},include_bytes!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/assets/{stem}.png\")) as &[u8]),\n"));
    }
    // Each directory entry points to its own PNG. A zero width denotes 256px
    // in the Windows icon format. The same artwork is used inside the player.
    let sizes = [16u32, 20, 24, 32, 40, 48, 64, 96, 128, 256];
    for (name, prefix) in [("player", ""), ("wordmark", "wordmark-")] {
        let mut ico = vec![0, 0, 1, 0, sizes.len() as u8, 0];
        let mut pictures = Vec::new();
        for size in sizes {
            let path = format!("/assets/brand/{prefix}{size}.png");
            let bytes = fs::read(&path[1..]).unwrap();
            assert_eq!(&bytes[16..20], &size.to_be_bytes());
            assert_eq!(&bytes[20..24], &size.to_be_bytes());
            let offset = 6 + sizes.len() * 16 + pictures.len();
            ico.extend_from_slice(&[size as u8, size as u8, 0, 0, 1, 0, 32, 0]);
            ico.extend((bytes.len() as u32).to_le_bytes());
            ico.extend((offset as u32).to_le_bytes());
            pictures.extend_from_slice(&bytes);
            index.push_str(&format!("(\"{name}-{size}\",include_bytes!(concat!(env!(\"CARGO_MANIFEST_DIR\"), {path:?})) as &[u8]),\n"));
        }
        ico.extend(pictures);
        fs::write(out.join(format!("{name}.ico")), ico).unwrap();
    }
    fs::write(out.join("icons.rs"), index + "]").unwrap();

    // Keep resource paths relative so rc.exe also works in a Unicode checkout.
    for file in ["version.rc", "player.manifest"] {
        fs::copy(Path::new("src").join(file), out.join(file)).unwrap();
    }
    fs::write(
        out.join("player.rc"),
        "1 ICON \"player.ico\"\n2 ICON \"wordmark.ico\"\n1 24 \"player.manifest\"\n#include \"version.rc\"\n",
    )
    .unwrap();
    tool(
        "rc.exe",
        Command::new("rc.exe").current_dir(&out).args([
            "/nologo",
            "/fo",
            "player.res",
            "player.rc",
        ]),
    );
    println!("cargo:rustc-link-arg-bins=/MANIFEST:NO");
    println!(
        "cargo:rustc-link-arg-bins={}",
        out.join("player.res").display()
    );
}
