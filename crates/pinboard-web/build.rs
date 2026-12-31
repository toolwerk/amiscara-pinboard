//! Embeds Toolwerk UI and the own files into the binary.
//!
//! Toolwerk UI comes from `.toolwerk/dist` (`scripts/toolwerk-dist.sh`,
//! never checked in). Every file is checked against size and SHA-256 of
//! its manifest. Without the folder the build stops, unless
//! `PINBOARD_WITHOUT_TOOLWERK=1` is set: then the pages have no look, which
//! is enough for tests of the rules in a public pipeline.

use std::fmt::Write as _;
use std::path::PathBuf;
use std::{env, fs};

use sha2::{Digest, Sha256};

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn entry(out: &mut String, name: &str, path: &std::path::Path, sum: &str) {
    let absolute = fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
    let _ = writeln!(out, "    Asset {{ path: {name:?}, sha256: {sum:?}, bytes: include_bytes!({:?}) }},", absolute.display().to_string());
}

fn main() {
    let here = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap_or_default());
    let dist = here.join("../../.toolwerk/dist");
    println!("cargo:rerun-if-env-changed=PINBOARD_WITHOUT_TOOLWERK");
    println!("cargo:rerun-if-changed={}", dist.join("manifest.json").display());
    let mut out = String::from("pub static ASSETS: &[Asset] = &[\n");
    match fs::read_to_string(dist.join("manifest.json")) {
        Ok(text) => {
            let manifest: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
            let Some(files) = manifest["files"].as_object() else { panic!("manifest.json von Toolwerk UI hat keine Dateiliste.") };
            for (name, info) in files {
                assert!(!name.contains("..") && !name.starts_with('/'), "Unzulässiger Pfad im Manifest: {name}");
                let path = dist.join(name);
                println!("cargo:rerun-if-changed={}", path.display());
                let bytes = fs::read(&path).unwrap_or_else(|_| panic!("Datei von Toolwerk UI fehlt: {name}"));
                let sum = hex(&Sha256::digest(&bytes));
                assert!(info["sha256"] == sum.as_str() && info["bytes"] == bytes.len(), "Prüfsumme von Toolwerk UI stimmt nicht: {name}");
                entry(&mut out, &format!("toolwerk/{name}"), &path, &sum);
            }
        }
        Err(_) if env::var("PINBOARD_WITHOUT_TOOLWERK").is_ok_and(|v| v == "1") => {
            println!("cargo:warning=Ohne Toolwerk UI gebaut: Die Oberfläche hat kein Aussehen.");
        }
        Err(_) => panic!("Toolwerk UI fehlt unter .toolwerk/dist. Bitte scripts/toolwerk-dist.sh ausführen."),
    }
    let own = here.join("assets");
    println!("cargo:rerun-if-changed={}", own.display());
    let mut files: Vec<PathBuf> = fs::read_dir(&own).map(|d| d.filter_map(|e| e.ok().map(|e| e.path())).collect()).unwrap_or_default();
    files.sort();
    for path in files.iter().filter(|p| p.is_file()) {
        println!("cargo:rerun-if-changed={}", path.display());
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let bytes = fs::read(path).unwrap_or_default();
        entry(&mut out, &name, path, &hex(&Sha256::digest(&bytes)));
    }
    out.push_str("];\n");
    let target = PathBuf::from(env::var("OUT_DIR").unwrap_or_default()).join("assets.rs");
    assert!(fs::write(target, out).is_ok(), "assets.rs konnte nicht geschrieben werden");
}
