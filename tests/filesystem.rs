mod common;
use common::Server;
use std::{
    fs,
    os::unix::fs::{PermissionsExt, symlink},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

#[test]
fn special_and_unreadable_entries_are_not_published() {
    let root = tempfile::tempdir().unwrap();
    assert!(
        std::process::Command::new("mkfifo")
            .arg(root.path().join("fifo"))
            .status()
            .unwrap()
            .success()
    );
    let _socket = std::os::unix::net::UnixListener::bind(root.path().join("socket")).unwrap();
    fs::write(root.path().join("private"), "SECRET").unwrap();
    fs::set_permissions(
        root.path().join("private"),
        fs::Permissions::from_mode(0o000),
    )
    .unwrap();
    fs::create_dir(root.path().join("index.html")).unwrap();
    let server = Server::start(root.path(), &["--enable-index"]);
    for path in ["/fifo", "/socket", "/private"] {
        assert!(server.raw(path).starts_with("HTTP/1.1 404"), "{path}");
    }
    let listing = server.raw("/");
    assert!(listing.starts_with("HTTP/1.1 200"));
    assert!(!listing.contains("data-name=\"fifo\""));
    assert!(!listing.contains("data-name=\"socket\""));
    assert!(!listing.contains("data-name=\"private\""));
    let disabled = Server::start(root.path(), &[]);
    assert!(disabled.raw("/").starts_with("HTTP/1.1 403"));
    fs::set_permissions(
        root.path().join("private"),
        fs::Permissions::from_mode(0o600),
    )
    .unwrap();
}

#[cfg(target_os = "linux")]
#[test]
fn non_utf8_names_are_omitted_on_filesystems_that_support_them() {
    use std::os::unix::ffi::OsStringExt;
    let root = tempfile::tempdir().unwrap();
    fs::write(
        root.path().join(std::ffi::OsString::from_vec(vec![0xff])),
        "bad name",
    )
    .unwrap();
    let server = Server::start(root.path(), &["--enable-index"]);
    let listing = server.raw("/");
    assert!(listing.contains("This directory is empty."));
    assert!(server.raw("/%FF").starts_with("HTTP/1.1 400"));
}

#[test]
fn controlled_leaf_and_parent_link_replacement_never_escape() {
    let root = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("secret"), "OUTSIDE SECRET").unwrap();
    fs::create_dir(root.path().join("dir")).unwrap();
    fs::write(root.path().join("dir/secret"), "inside").unwrap();
    fs::write(root.path().join("leaf"), "inside").unwrap();
    let server = Server::start(root.path(), &[]);
    let active = Arc::new(AtomicBool::new(true));
    let running = active.clone();
    let base = root.path().to_owned();
    let target = outside.path().to_owned();
    let writer = std::thread::spawn(move || {
        while running.load(Ordering::Relaxed) {
            fs::remove_file(base.join("leaf")).unwrap();
            symlink(target.join("secret"), base.join("leaf")).unwrap();
            fs::remove_file(base.join("leaf")).unwrap();
            fs::write(base.join("leaf"), "inside").unwrap();
            fs::rename(base.join("dir"), base.join("held")).unwrap();
            symlink(&target, base.join("dir")).unwrap();
            fs::remove_file(base.join("dir")).unwrap();
            fs::rename(base.join("held"), base.join("dir")).unwrap();
        }
    });
    let mut escaped = false;
    for _ in 0..100 {
        for path in ["/leaf", "/dir/secret"] {
            escaped |= server.raw(path).contains("OUTSIDE SECRET");
        }
    }
    active.store(false, Ordering::Relaxed);
    writer.join().unwrap();
    assert!(!escaped);
    let root_link = outside.path().join("root-link");
    symlink(root.path(), &root_link).unwrap();
    let linked = Server::start(&root_link, &[]);
    assert!(linked.raw("/dir/secret").contains("inside"));
}
