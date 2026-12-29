//! Pack the files selected by tools/runtime.ps1 into the Windows executable.
//! No archive paths, offsets or hashes are read from user-writable files at run time.
use flate2::{Compression, write::DeflateEncoder};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

// SHA-256 over sorted relative paths, each followed by a zero and the binary
// SHA-256 of that file in the pinned VideoLAN 3.0.24 x64 distribution. Exclude
// the two generated files (the local plugin index and runtime manifest).
const DISTRIBUTION: &str = "5bba0c86a4d55a45ddec0e846090df90fb64a5fe2183adcc7848a161967b6a6c";

fn collect(root: &Path, dir: &Path, files: &mut Vec<(String, PathBuf)>) {
    for item in fs::read_dir(dir).expect("Run ./build.ps1 to prepare libVLC") {
        let path = item.unwrap().path();
        let kind = fs::symlink_metadata(&path).unwrap().file_type();
        if kind.is_dir() {
            collect(root, &path, files);
        } else {
            assert!(kind.is_file(), "Unexpected runtime file type");
            let name = path
                .strip_prefix(root)
                .unwrap()
                .to_str()
                .unwrap()
                .replace('\\', "/");
            files.push((name, path));
        }
    }
}

fn record(hasher: &mut Sha256, name: &str, digest: &[u8]) {
    hasher.update(name.as_bytes());
    hasher.update([0]);
    hasher.update(digest);
}

pub fn pack(out: &Path) {
    let root = Path::new("dist/runtime");
    let mut files = vec![];
    println!("cargo:rerun-if-changed=dist/runtime");
    println!("cargo:rerun-if-changed=tools/embed.rs");
    collect(root, root, &mut files);
    files.sort_by(|a, b| a.0.cmp(&b.0));
    assert!(root.join("runtime.json").is_file() && root.join("plugins/plugins.dat").is_file());
    let engine_count = files.len();
    for doc in [
        "LICENSE",
        "ATTRIBUTION.md",
        "licenses/gpui-APACHE.txt",
        "licenses/libvlc-LGPL.txt",
        "licenses/OFL-Inter.txt",
        "licenses/tweak-ui-MIT.txt",
        "licenses/rust-dependencies.txt",
    ] {
        println!("cargo:rerun-if-changed={doc}");
        files.push((doc.into(), doc.into()));
    }
    let rustc = std::env::var_os("RUSTC").unwrap();
    let result = std::process::Command::new(rustc)
        .args(["--print", "sysroot"])
        .output()
        .unwrap();
    assert!(result.status.success());
    let copyright = Path::new(String::from_utf8_lossy(&result.stdout).trim())
        .join("share/doc/rust/COPYRIGHT-library.html");
    if copyright.is_file() {
        files.push(("licenses/rust-standard-library.html".into(), copyright));
    }
    let mut upstream = Sha256::new();
    let mut manifest = Sha256::new();
    let mut packed = fs::File::create(out.join("runtime.bin")).unwrap();
    let mut offset = 0usize;
    let mut entries = String::from("static ENTRIES:&[Entry]=&[\n");
    for (i, (name, path)) in files.into_iter().enumerate() {
        let bytes = fs::read(path).unwrap();
        let digest: [u8; 32] = Sha256::digest(&bytes).into();
        if i < engine_count && name != "plugins/plugins.dat" && name != "runtime.json" {
            record(&mut upstream, &name, &digest);
        }
        record(&mut manifest, &name, &digest);
        let mut compressor = DeflateEncoder::new(Vec::new(), Compression::default());
        compressor.write_all(&bytes).unwrap();
        let compressed = compressor.finish().unwrap();
        packed.write_all(&compressed).unwrap();
        let end = offset + compressed.len();
        entries.push_str(&format!(
            "Entry{{name:{name:?},hash:{digest:?},size:{},offset:{offset},end:{end}}},\n",
            bytes.len()
        ));
        offset = end;
    }
    let upstream = upstream
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    assert_eq!(
        upstream, DISTRIBUTION,
        "Local runtime differs from the verified VideoLAN files. Rebuild with ./build.ps1 -RefreshRuntime."
    );
    let id = manifest.finalize()[..12]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    entries.push_str(&format!("];\nconst BUNDLE:&str=\"vlc-3.0.24-{id}\";\n"));
    fs::write(out.join("catalog.rs"), entries).unwrap();
}
