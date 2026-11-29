use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{fs, process::Command};

fn download(url: &str) -> Vec<u8> {
    let output = Command::new("curl")
        .args(["-q", "-fsSL", url])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "anonymous download failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    output.stdout
}

#[test]
#[ignore = "requires a published public release and curl; run the installer acceptance gate"]
fn published_public_installer_verifies_and_uninstalls_in_owned_destination() {
    let version =
        std::env::var("SAZANKA_INSTALL_VERSION").expect("Select the published version explicitly");
    let target = std::env::var("CRAFTGUILD_TARGET").unwrap();
    let root = tempfile::tempdir().unwrap();
    let installer = root.path().join("tagged installer.sh");
    fs::write(
        &installer,
        download(&format!(
            "https://raw.githubusercontent.com/craftguild/sazanka.rs/v{version}/scripts/install.sh"
        )),
    )
    .unwrap();
    let destination = root.path().join("temporary bin with spaces");
    let sidecars = root.path().join("release assets");
    fs::create_dir(&sidecars).unwrap();
    let basename = format!("sazanka-v{version}-{target}");
    for name in [
        basename.clone(),
        format!("{basename}.bom.json"),
        format!("SHA256SUMS-{target}.txt"),
    ] {
        fs::write(
            sidecars.join(&name),
            download(&format!(
                "https://github.com/craftguild/sazanka.rs/releases/download/v{version}/{name}"
            )),
        )
        .unwrap();
    }
    for pinned in [true, false] {
        let mut command = Command::new("sh");
        for variable in [
            "GH_TOKEN",
            "GITHUB_TOKEN",
            "GH_ENTERPRISE_TOKEN",
            "GITHUB_ENTERPRISE_TOKEN",
        ] {
            command.env_remove(variable);
        }
        command.arg(&installer).arg("--bindir").arg(&destination);
        if pinned {
            command.args(["--version", &version]);
        }
        let output = command.output().unwrap();
        assert!(
            output.status.success(),
            "installer failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let installed = destination.join("sazanka");
        let bytes = fs::read(&installed).unwrap();
        assert_eq!(bytes, fs::read(sidecars.join(&basename)).unwrap());
        let digest = format!("{:x}", Sha256::digest(&bytes));
        let checksums =
            fs::read_to_string(sidecars.join(format!("SHA256SUMS-{target}.txt"))).unwrap();
        assert!(
            checksums
                .lines()
                .any(|line| line == format!("{digest}  {basename}"))
        );
        let sbom = Command::new(&installed)
            .arg("sbom")
            .env("PATH", "")
            .output()
            .unwrap();
        assert!(sbom.status.success());
        assert_eq!(
            sbom.stdout,
            fs::read(sidecars.join(format!("{basename}.bom.json"))).unwrap()
        );
        let value: Value = serde_json::from_slice(&sbom.stdout).unwrap();
        assert_eq!(value["metadata"]["component"]["version"], version);
        let facts: Value = serde_json::from_str(
            value["metadata"]["properties"]
                .as_array()
                .unwrap()
                .iter()
                .find(|property| property["name"] == "craftguild:build")
                .unwrap()["value"]
                .as_str()
                .unwrap(),
        )
        .unwrap();
        let head = Command::new("git")
            .args(["rev-parse", "HEAD"])
            .output()
            .unwrap();
        let head = String::from_utf8(head.stdout).unwrap();
        assert_eq!(facts["commit"], head.trim());
        assert_eq!(facts["target"], target);
        assert_eq!(facts["profile"], "release");
        assert_eq!(facts["dirty"], "clean");
        let identity = Command::new(&installed)
            .arg("--version")
            .env("PATH", "")
            .output()
            .unwrap();
        assert!(identity.status.success());
        assert!(
            String::from_utf8(identity.stdout)
                .unwrap()
                .contains(head.trim())
        );
        fs::write(destination.join("keep"), "preserve").unwrap();
        assert!(
            Command::new("sh")
                .arg(&installer)
                .arg("--uninstall")
                .arg("--bindir")
                .arg(&destination)
                .env("PATH", "/usr/bin:/bin")
                .status()
                .unwrap()
                .success()
        );
        assert!(!installed.exists());
        assert_eq!(
            fs::read_to_string(destination.join("keep")).unwrap(),
            "preserve"
        );
    }
}
