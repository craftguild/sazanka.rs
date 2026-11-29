mod common;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{fs, path::PathBuf, process::Command};

#[test]
#[ignore = "requires the engine-produced native artifact; run make acceptance"]
fn selected_native_binary_matches_its_receipt_sbom_and_assets() {
    let receipt: Value =
        serde_json::from_slice(&fs::read(".craftguild/sazanka/receipt.json").unwrap()).unwrap();
    let output = PathBuf::from(receipt["context"]["output"].as_str().unwrap());
    assert_eq!(
        common::binary(),
        output,
        "acceptance must select the actual engine output"
    );
    let bytes = fs::read(&output).unwrap();
    assert_eq!(
        format!("{:x}", Sha256::digest(&bytes)),
        receipt["outputs"]["sazanka"]
    );
    let facts = &receipt["prepared"]["build"];
    let version = Command::new(&output)
        .arg("--version")
        .env("PATH", "")
        .output()
        .unwrap();
    assert!(version.status.success());
    let version = String::from_utf8(version.stdout).unwrap();
    for key in ["version", "commit", "compiler", "target", "profile"] {
        assert!(
            version.contains(facts[key].as_str().unwrap()),
            "identity {key}"
        );
    }
    if std::env::var_os("SAZANKA_REQUIRE_CLEAN").is_some() {
        assert_eq!(facts["dirty"], "clean");
        let head = Command::new("git")
            .args(["rev-parse", "HEAD"])
            .output()
            .unwrap();
        assert_eq!(
            facts["commit"],
            String::from_utf8(head.stdout).unwrap().trim()
        );
    }
    let embedded = Command::new(&output)
        .arg("sbom")
        .env("PATH", "")
        .output()
        .unwrap();
    assert!(embedded.status.success());
    let sidecar = fs::read(receipt["prepared"]["sbom"].as_str().unwrap()).unwrap();
    assert_eq!(embedded.stdout, sidecar);
    assert_eq!(
        format!("{:x}", Sha256::digest(&sidecar)),
        receipt["prepared"]["sbom_sha256"]
    );
    let sbom: Value = serde_json::from_slice(&sidecar).unwrap();
    assert_eq!(
        sbom["metadata"]["component"]["licenses"][0]["expression"],
        "MIT OR Apache-2.0"
    );
    for (name, license) in [
        ("tailwindcss", "MIT"),
        ("lucide-static", "ISC"),
        ("IBM Plex Sans JP", "OFL-1.1"),
        ("IBM Plex Mono", "OFL-1.1"),
    ] {
        let component = sbom["components"]
            .as_array()
            .unwrap()
            .iter()
            .find(|component| component["name"] == name)
            .unwrap();
        assert_eq!(component["licenses"][0]["expression"], license);
    }
    let root = tempfile::tempdir().unwrap();
    fs::write(root.path().join("photo"), b"\x89PNG\r\n\x1a\n").unwrap();
    fs::write(root.path().join("source.rs"), "fn main() {}").unwrap();
    fs::write(root.path().join("opaque"), [0, 255, 1, 2]).unwrap();
    let server = common::Server::start(root.path(), &["--enable-index"]);
    let html = server.raw("/");
    assert!(html.contains(&fs::read_to_string(".generated/index.css").unwrap()));
    assert!(html.contains(&fs::read_to_string(".generated/index.js").unwrap()));
    assert!(html.contains("data:font/woff2;base64,"));
    assert!(html.contains("Lucide icons"));
    assert!(html.contains("SIL OPEN FONT LICENSE"));
    for icon in ["file-image", "file-code-corner", "file-question-mark"] {
        let svg = fs::read_to_string(format!(".generated/icons/{icon}.svg")).unwrap();
        assert!(html.contains(&svg), "embedded type icon {icon}");
    }
}
