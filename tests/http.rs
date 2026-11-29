mod common;
use common::Server;
use reqwest::{Client, StatusCode, header};
use std::{fs, os::unix::fs::symlink};

#[tokio::test]
async fn files_validators_ranges_and_completion() {
    let root = tempfile::tempdir().unwrap();
    fs::write(root.path().join("hello.txt"), "hello world").unwrap();
    fs::write(root.path().join("empty.txt"), "").unwrap();
    fs::write(root.path().join("unknown.zzznotknown"), "binary").unwrap();
    let server = Server::start(root.path(), &[]);
    let client = Client::new();
    let response = client
        .get(server.url("/hello.txt?q=1"))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert!(
        response.headers()[header::CONTENT_TYPE]
            .to_str()
            .unwrap()
            .starts_with("text/plain")
    );
    let modified = response.headers()[header::LAST_MODIFIED].clone();
    assert_eq!(response.text().await.unwrap(), "hello world");
    let record = server.record();
    assert_eq!(record["body_bytes_sent"], 11);
    assert_eq!(record["completion"], "complete");
    assert_eq!(record["request"], "GET /hello.txt?q=1 HTTP/1.1");
    assert!(record["remote_user"].is_null());
    assert_eq!(record["client_ip_source"], "peer");
    for (range, status, body) in [
        ("bytes=0-4", 206, "hello"),
        ("bytes=100-101", 416, "Range Not Satisfiable\n"),
        ("bytes=0-1,3-4", 200, "hello world"),
        ("bytes=invalid", 416, "Range Not Satisfiable\n"),
    ] {
        let response = client
            .get(server.url("/hello.txt"))
            .header(header::RANGE, range)
            .send()
            .await
            .unwrap();
        assert_eq!(response.status().as_u16(), status, "{range}");
        assert_eq!(response.text().await.unwrap(), body);
        assert_eq!(server.record()["status"], status);
    }
    let response = client.head(server.url("/hello.txt")).send().await.unwrap();
    assert_eq!(response.headers()[header::CONTENT_LENGTH], "11");
    assert!(response.bytes().await.unwrap().is_empty());
    assert_eq!(server.record()["body_bytes_sent"], 0);
    let response = client
        .get(server.url("/hello.txt"))
        .header(header::IF_MODIFIED_SINCE, modified)
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::NOT_MODIFIED);
    assert!(response.bytes().await.unwrap().is_empty());
    assert_eq!(server.record()["body_bytes_sent"], 0);
    let response = client
        .get(server.url("/unknown.zzznotknown"))
        .send()
        .await
        .unwrap();
    assert_eq!(
        response.headers()[header::CONTENT_TYPE],
        "application/octet-stream"
    );
    response.bytes().await.unwrap();
    server.record();
    let response = client.post(server.url("/.hidden")).send().await.unwrap();
    assert_eq!(response.status(), StatusCode::METHOD_NOT_ALLOWED);
    assert_eq!(response.headers()[header::ALLOW], "GET, HEAD");
    response.bytes().await.unwrap();
    server.record();
    let response = client.get(server.url("/empty.txt")).send().await.unwrap();
    assert!(response.bytes().await.unwrap().is_empty());
    let empty = server.record();
    assert_eq!(empty["body_bytes_sent"], 0);
    assert_eq!(empty["completion"], "complete");
    assert!(server.logs.try_recv().is_err(), "no duplicate completions");
}

#[tokio::test]
async fn large_file_stream_and_client_abort_have_truthful_byte_counts() {
    let root = tempfile::tempdir().unwrap();
    let file = fs::File::create(root.path().join("large")).unwrap();
    file.set_len(16 * 1024 * 1024).unwrap();
    let server = Server::start(root.path(), &[]);
    let client = Client::new();
    let bytes = client
        .get(server.url("/large"))
        .send()
        .await
        .unwrap()
        .bytes()
        .await
        .unwrap();
    assert_eq!(bytes.len(), 16 * 1024 * 1024);
    assert!(bytes.iter().all(|byte| *byte == 0));
    let completed = server.record();
    assert_eq!(completed["body_bytes_sent"], bytes.len());
    assert_eq!(completed["completion"], "complete");
    file.set_len(2 * 1024 * 1024 * 1024).unwrap();
    use std::io::{Read, Write};
    let mut stream = std::net::TcpStream::connect(&server.address).unwrap();
    stream
        .set_read_timeout(Some(std::time::Duration::from_secs(5)))
        .unwrap();
    stream
        .write_all(b"GET /large HTTP/1.1\r\nHost: localhost\r\n\r\n")
        .unwrap();
    let mut first = [0; 1024];
    assert!(stream.read(&mut first).unwrap() > 0);
    stream.shutdown(std::net::Shutdown::Both).unwrap();
    drop(stream);
    let aborted = server.record();
    assert_eq!(aborted["completion"], "aborted");
    assert_eq!(aborted["status"], 200);
    assert!(aborted["body_bytes_sent"].as_u64().unwrap() < 2 * 1024 * 1024 * 1024);
    assert!(server.logs.try_recv().is_err());
}

#[tokio::test]
async fn actual_tcp_peer_controls_header_identity() {
    let root = tempfile::tempdir().unwrap();
    fs::write(root.path().join("file"), "ok").unwrap();
    let untrusted = Server::start(root.path(), &[]);
    let trusted = Server::start(root.path(), &["--trusted-proxy", "127.0.0.1/32"]);
    for (server, expected, source) in [
        (&untrusted, "127.0.0.1", "peer"),
        (&trusted, "2001:db8::7", "cf_connecting_ipv6"),
    ] {
        let response = Client::new()
            .get(server.url("/file"))
            .header("cf-connecting-ip", "240.1.2.3")
            .header("cf-connecting-ipv6", "2001:db8::7")
            .send()
            .await
            .unwrap();
        assert_eq!(response.text().await.unwrap(), "ok");
        let record = server.record();
        assert_eq!(record["remote_addr"], expected);
        assert_eq!(record["client_ip_source"], source);
        assert_eq!(record["peer_addr"], "127.0.0.1");
    }
}

#[tokio::test]
async fn directories_names_and_safe_redirects() {
    let root = tempfile::tempdir().unwrap();
    fs::create_dir(root.path().join("empty")).unwrap();
    fs::create_dir(root.path().join("site")).unwrap();
    fs::write(root.path().join("site/index.html"), "<h1>site</h1>").unwrap();
    for name in [
        "space + 日本語.txt",
        "<img src=x onerror=alert(1)>&\".txt",
        "percent%2e.txt",
        "line\nbreak.txt",
    ] {
        fs::write(root.path().join(name), name).unwrap();
    }
    let server = Server::start(root.path(), &["--enable-index"]);
    let client = Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .unwrap();
    let response = client.get(server.url("/site/")).send().await.unwrap();
    assert_eq!(response.text().await.unwrap(), "<h1>site</h1>");
    let response = client.get(server.url("/empty/")).send().await.unwrap();
    assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
    assert!(
        response.headers()["content-security-policy"]
            .to_str()
            .unwrap()
            .contains("sha256-")
    );
    assert!(
        response
            .text()
            .await
            .unwrap()
            .contains("This directory is empty.")
    );
    assert!(
        server
            .raw("//empty?q=1")
            .contains("location: /empty/?q=1\r\n")
    );
    let html = client
        .get(server.url("/"))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(!html.contains("<img src=x onerror="));
    assert!(html.contains("onerror=alert(1)"));
    assert!(html.contains("lucide-chevron-up"));
    for name in ["space + 日本語.txt", "percent%2e.txt", "line\nbreak.txt"] {
        let path = sazanka::filesystem::url::segment(name);
        assert_eq!(
            client
                .get(server.url(&format!("/{path}")))
                .send()
                .await
                .unwrap()
                .text()
                .await
                .unwrap(),
            name
        );
    }
    let disabled = Server::start(root.path(), &[]);
    assert_eq!(
        client
            .get(disabled.url("/empty/"))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::FORBIDDEN
    );
    let response = client.get(disabled.url("/site/")).send().await.unwrap();
    assert!(response.headers().get("content-security-policy").is_none());
    assert_eq!(response.text().await.unwrap(), "<h1>site</h1>");
}

#[test]
fn publication_boundary_and_root_capability() {
    let root = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("secret"), "OUTSIDE SECRET").unwrap();
    fs::write(root.path().join("public"), "public").unwrap();
    fs::write(root.path().join(".hidden"), "hidden").unwrap();
    fs::create_dir(root.path().join(".hidden-dir")).unwrap();
    fs::create_dir(root.path().join("real")).unwrap();
    symlink("public", root.path().join("internal")).unwrap();
    symlink(outside.path(), root.path().join("external")).unwrap();
    symlink("missing", root.path().join("broken")).unwrap();
    symlink("real", root.path().join("parent")).unwrap();
    symlink(
        outside.path().join("secret"),
        root.path().join("index.html"),
    )
    .unwrap();
    let server = Server::start(root.path(), &["--enable-index"]);
    for path in [
        "/.hidden",
        "/.hidden-dir/",
        "/%2Ehidden",
        "/../secret",
        "/%2e%2e/secret",
        "/a%2fb",
        "/a%5cb",
        "/a%00b",
        "/internal",
        "/external/secret",
        "/broken",
        "/parent/",
        "/index.html",
    ] {
        assert!(server.raw(path).starts_with("HTTP/1.1 404"), "{path}");
    }
    for path in ["/%", "/%GG", "/%FF"] {
        assert!(server.raw(path).starts_with("HTTP/1.1 400"), "{path}");
    }
    let html = server.raw("/");
    assert!(!html.contains("OUTSIDE SECRET"));
    assert!(!html.contains("data-name=\"internal\""));
    assert!(html.contains("data-name=\"public\""));
    let retained = sazanka::filesystem::SafeRoot::open(root.path()).unwrap();
    let moved = outside.path().join("moved-root");
    fs::rename(root.path(), &moved).unwrap();
    fs::create_dir(root.path()).unwrap();
    fs::write(root.path().join("public"), "REPLACEMENT").unwrap();
    let sazanka::filesystem::Node::File(mut file) = retained.resolve(&["public".into()]).unwrap()
    else {
        panic!()
    };
    let mut content = String::new();
    std::io::Read::read_to_string(&mut file, &mut content).unwrap();
    assert_eq!(content, "public");
}
