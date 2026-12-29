#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    reason = "a build script reports failure by panicking"
)]

use std::path::{Path, PathBuf};
use std::{env, fs};

struct Artefact {
    version_file: &'static str,
    artifacts: &'static str,
    file: &'static str,
    name: &'static str,
    what: &'static str,
}

const CROSSINGS: Artefact = Artefact {
    version_file: "crossings.version",
    artifacts: "data/medallion/gold/artifact=crossings",
    file: "crossings.pointset",
    name: "PACKED",
    what: "crossings",
};

const REPLAYS: Artefact = Artefact {
    version_file: "map.version",
    artifacts: "data/medallion/gold/artifact=map",
    file: "journeys.replays",
    name: "REPLAYS",
    what: "replays",
};

fn main() {
    let app = app_root();
    let declarations: String = [CROSSINGS, REPLAYS]
        .iter()
        .map(|artefact| declare(&app, artefact))
        .collect();
    let out = PathBuf::from(env::var("OUT_DIR").expect("cargo sets OUT_DIR")).join("carried.rs");
    fs::write(&out, declarations).unwrap_or_else(|err| panic!("write {}: {err}", out.display()));
}

fn declare(app: &Path, artefact: &Artefact) -> String {
    let version_file = app.join(artefact.version_file);
    let version = fs::read_to_string(&version_file)
        .unwrap_or_else(|err| panic!("read {}: {err}", version_file.display()))
        .trim()
        .to_string();

    let packed = app
        .join(artefact.artifacts)
        .join(format!("version={version}"))
        .join(artefact.file);
    let bytes = fs::metadata(&packed)
        .unwrap_or_else(|err| panic!("read {}: {err}", packed.display()))
        .len();

    println!("cargo:rerun-if-changed={}", version_file.display());
    println!("cargo:rerun-if-changed={}", packed.display());

    let Artefact {
        version_file,
        name,
        what,
        ..
    } = artefact;
    format!(
        "/// The {what} `{version}` packed, as `{version_file}` names them.\n\
         static {name}: &Aligned<[u8; {bytes}]> = &Aligned(*include_bytes!({packed:?}));\n"
    )
}

fn app_root() -> PathBuf {
    let manifest = env::var("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR");
    Path::new(&manifest)
        .ancestors()
        .nth(4)
        .expect("the crate sits four deep in the app")
        .to_path_buf()
}
