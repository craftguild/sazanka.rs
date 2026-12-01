mod common;
use common::{Server, binary};
use std::{
    fs,
    io::{Read, Write},
    net::{Shutdown, TcpListener, TcpStream},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

#[test]
fn cli_is_offline_and_startup_failures_are_distinct() {
    for args in [
        vec![],
        vec!["-h"],
        vec!["--help"],
        vec!["-V"],
        vec!["--version"],
        vec!["sbom"],
    ] {
        let output = Command::new(binary())
            .args(&args)
            .env("PATH", "")
            .output()
            .unwrap();
        assert!(output.status.success());
        assert!(output.stderr.is_empty());
        assert!(!output.stdout.is_empty());
        if args.first() != Some(&"sbom") {
            assert!(
                output
                    .stdout
                    .starts_with(include_bytes!("../assets/banner.txt"))
            );
        }
    }
    let root_help = Command::new(binary()).output().unwrap().stdout;
    assert_eq!(
        root_help,
        Command::new(binary())
            .arg("--help")
            .output()
            .unwrap()
            .stdout
    );
    for args in [
        vec!["serve"],
        vec!["serve", "--document-root", ".", "--bind-port", "65536"],
        vec![
            "serve",
            "--document-root",
            ".",
            "--trusted-proxy",
            "bad",
            "--json",
        ],
    ] {
        let output = Command::new(binary()).args(args).output().unwrap();
        assert_eq!(output.status.code(), Some(2));
        assert!(output.stdout.is_empty());
        assert!(String::from_utf8_lossy(&output.stderr).contains("error:"));
    }
    let root = tempfile::tempdir().unwrap();
    use std::os::unix::fs::PermissionsExt;
    let unreadable = root.path().join("unreadable");
    fs::create_dir(&unreadable).unwrap();
    fs::set_permissions(&unreadable, fs::Permissions::from_mode(0o000)).unwrap();
    fs::write(root.path().join("file"), "x").unwrap();
    for path in [
        root.path().join("missing"),
        root.path().join("file"),
        unreadable.clone(),
    ] {
        let output = Command::new(binary())
            .args(["serve", "--document-root"])
            .arg(path)
            .args(["--json", "--bind-port", "0"])
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(1));
        assert!(output.stdout.is_empty());
        let diagnostics: Vec<serde_json::Value> = String::from_utf8(output.stderr)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        assert!(
            diagnostics
                .iter()
                .any(|line| line["event"] == "startup_failure")
        );
    }
    fs::set_permissions(&unreadable, fs::Permissions::from_mode(0o700)).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let output = Command::new(binary())
        .args(["serve", "--document-root"])
        .arg(root.path())
        .args([
            "--bind-host",
            "127.0.0.1",
            "--bind-port",
            &listener.local_addr().unwrap().port().to_string(),
        ])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
}

#[test]
fn idle_keepalive_and_repeated_signals_exit_cleanly() {
    let root = tempfile::tempdir().unwrap();
    let mut server = Server::start(root.path(), &[]);
    let _idle = TcpStream::connect(&server.address).unwrap();
    let mut keepalive = TcpStream::connect(&server.address).unwrap();
    keepalive
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    keepalive
        .write_all(b"HEAD / HTTP/1.1\r\nHost: localhost\r\n\r\n")
        .unwrap();
    let mut buf = [0; 1024];
    assert!(keepalive.read(&mut buf).unwrap() > 0);
    assert_eq!(server.record()["body_bytes_sent"], 0);
    let start = Instant::now();
    server.signal("-TERM");
    // Deliver a second signal while the process may still be draining.
    let _ = Command::new("kill")
        .args(["-INT", &server.child.id().to_string()])
        .status();
    assert!(server.wait().success());
    assert!(start.elapsed() < Duration::from_secs(7));
}

#[test]
fn active_stream_is_aborted_at_the_first_signal_deadline() {
    let root = tempfile::tempdir().unwrap();
    fs::File::create(root.path().join("large"))
        .unwrap()
        .set_len(2 * 1024 * 1024 * 1024)
        .unwrap();
    let mut server = Server::start(root.path(), &[]);
    let mut stream = TcpStream::connect(&server.address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    stream
        .write_all(b"GET /large HTTP/1.1\r\nHost: localhost\r\n\r\n")
        .unwrap();
    let mut first = [0; 1024];
    assert!(stream.read(&mut first).unwrap() > 0);
    let start = Instant::now();
    server.signal("-TERM");
    std::thread::sleep(Duration::from_secs(2));
    server.signal("-INT");
    assert!(server.wait().success());
    let elapsed = start.elapsed();
    assert!(elapsed >= Duration::from_secs(4));
    assert!(
        elapsed < Duration::from_secs(7),
        "repeated signal must not reset deadline"
    );
    let record = server.record();
    assert_eq!(record["status"], 200);
    assert_eq!(record["completion"], "aborted");
    assert!(record["body_bytes_sent"].as_u64().unwrap() < 2 * 1024 * 1024 * 1024);
}

#[test]
fn closed_stdout_terminates_with_failure() {
    let root = tempfile::tempdir().unwrap();
    let (read, write) = std::os::unix::net::UnixStream::pair().unwrap();
    let mut server = Server::start_output(
        root.path(),
        &[],
        Stdio::from(std::os::fd::OwnedFd::from(write)),
    );
    // Shutdown affects inherited peer handles too, unlike dropping one reader.
    read.shutdown(Shutdown::Both).unwrap();
    drop(read);
    let _ = server.raw("/missing");
    assert_eq!(server.wait().code(), Some(1));
    let diagnostics: Vec<_> = server.diagnostics.try_iter().collect();
    assert_eq!(
        diagnostics
            .iter()
            .filter(|line| line["event"] == "stdout_failure")
            .count(),
        1
    );
}

#[test]
fn blocked_stdout_does_not_make_shutdown_unbounded() {
    let root = tempfile::tempdir().unwrap();
    let (read, write) = std::io::pipe().unwrap();
    // Fill only the owned output pipe through large admitted header values.
    let mut server = Server::start_output(root.path(), &[], Stdio::from(write));
    for _ in 0..100 {
        let mut stream = TcpStream::connect(&server.address).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        write!(
            stream,
            "GET / HTTP/1.1\r\nHost: localhost\r\nUser-Agent: {}\r\nConnection: close\r\n\r\n",
            "x".repeat(4096)
        )
        .unwrap();
        let mut response = Vec::new();
        stream.read_to_end(&mut response).unwrap();
    }
    let start = Instant::now();
    server.signal("-TERM");
    assert_eq!(server.wait().code(), Some(1));
    assert!(start.elapsed() < Duration::from_secs(7));
    drop(read);
}

#[test]
fn blocked_stderr_does_not_delay_signal_shutdown() {
    let root = tempfile::tempdir().unwrap();
    let (mut read, mut write) = std::os::unix::net::UnixStream::pair().unwrap();
    let mut child = Command::new(binary())
        .args(["serve", "--document-root"])
        .arg(root.path())
        .args(["--bind-host", "127.0.0.1", "--bind-port", "0", "--json"])
        .stdout(Stdio::null())
        .stderr(Stdio::from(std::os::fd::OwnedFd::from(
            write.try_clone().unwrap(),
        )))
        .spawn()
        .unwrap();
    read.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    let mut startup = std::io::BufReader::new(read.try_clone().unwrap());
    loop {
        let mut line = String::new();
        if std::io::BufRead::read_line(&mut startup, &mut line).unwrap_or(0) == 0 {
            let _ = child.kill();
            let _ = child.wait();
            panic!("missing readiness diagnostic");
        }
        let value: serde_json::Value = serde_json::from_str(&line).unwrap();
        if value["event"] == "serving" {
            break;
        }
    }
    drop(startup);
    // Fill stderr only after this child has confirmed its own port-0 listener.
    write.set_nonblocking(true).unwrap();
    while write.write(&[0; 8192]).is_ok() {}
    write.set_nonblocking(false).unwrap();
    let deadline = Instant::now() + Duration::from_secs(7);
    assert!(
        Command::new("kill")
            .args(["-TERM", &child.id().to_string()])
            .status()
            .unwrap()
            .success()
    );
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if Instant::now() > deadline {
            child.kill().unwrap();
            panic!("blocked stderr prevented exit");
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    read.set_nonblocking(true).unwrap();
    let mut diagnostics = Vec::new();
    let _ = read.read_to_end(&mut diagnostics);
    assert!(
        status.success(),
        "status={status:?}; diagnostics={}",
        String::from_utf8_lossy(&diagnostics).trim_start_matches('\0')
    );
    drop(read);
}
