use axum::{
    body::Body,
    http::{HeaderMap, HeaderValue, Request},
};
use http_body_util::BodyExt;
use sazanka::logging::{Completion, Diagnostics, Logger, Record, proxy::client, record::escaped};
use std::{
    io,
    net::IpAddr,
    sync::{Arc, Condvar, Mutex},
    time::Duration,
};

#[test]
fn proxy_policy_and_single_bare_ip_values() {
    let peer: IpAddr = "127.0.0.1".parse().unwrap();
    let trust = ["127.0.0.0/8".parse().unwrap()];
    for (ip, ipv6, expected, source) in [
        (Some("203.0.113.7"), None, "203.0.113.7", "cf_connecting_ip"),
        (
            Some("2001:db8::1"),
            Some("2001:db8::2"),
            "2001:db8::1",
            "cf_connecting_ip",
        ),
        (
            Some("240.1.2.3"),
            Some("2001:db8::2"),
            "2001:db8::2",
            "cf_connecting_ipv6",
        ),
        (Some("240.1.2.3"), None, "127.0.0.1", "peer"),
        (
            Some("255.255.255.255"),
            Some("1.2.3.4"),
            "127.0.0.1",
            "peer",
        ),
        (None, Some("2001:db8::2"), "127.0.0.1", "peer"),
        (Some("203.0.113.7, 1.2.3.4"), None, "127.0.0.1", "peer"),
        (Some("203.0.113.7:80"), None, "127.0.0.1", "peer"),
        (Some("fe80::1%en0"), None, "127.0.0.1", "peer"),
        (Some("garbage"), None, "127.0.0.1", "peer"),
    ] {
        let mut headers = HeaderMap::new();
        if let Some(value) = ip {
            headers.insert("cf-connecting-ip", HeaderValue::from_str(value).unwrap());
        }
        if let Some(value) = ipv6 {
            headers.insert("cf-connecting-ipv6", HeaderValue::from_str(value).unwrap());
        }
        headers.insert("x-forwarded-for", "1.2.3.4".parse().unwrap());
        headers.insert("forwarded", "for=1.2.3.4".parse().unwrap());
        headers.insert("x-real-ip", "1.2.3.4".parse().unwrap());
        headers.insert("true-client-ip", "1.2.3.4".parse().unwrap());
        assert_eq!(
            client(peer, &trust, &headers),
            (expected.parse().unwrap(), source)
        );
        assert_eq!(client(peer, &[], &headers), (peer, "peer"));
        headers.append("cf-connecting-ip", "203.0.113.7".parse().unwrap());
        if ip.is_some() {
            assert_eq!(client(peer, &trust, &headers), (peer, "peer"));
        }
    }
    let peer6: IpAddr = "::1".parse().unwrap();
    let mut headers = HeaderMap::new();
    headers.insert("cf-connecting-ip", "2001:db8::99".parse().unwrap());
    assert_eq!(
        client(peer6, &["::1/128".parse().unwrap()], &headers).0,
        "2001:db8::99".parse::<IpAddr>().unwrap()
    );
    headers.insert("cf-connecting-ip", "240.1.1.1".parse().unwrap());
    headers.append("cf-connecting-ipv6", "2001:db8::1".parse().unwrap());
    headers.append("cf-connecting-ipv6", "2001:db8::2".parse().unwrap());
    assert_eq!(
        client(peer6, &["::1/128".parse().unwrap()], &headers),
        (peer6, "peer")
    );
}

fn record() -> Record {
    Record::new(
        &Request::builder()
            .uri("/file?q=1")
            .body(Body::empty())
            .unwrap(),
        "127.0.0.1".parse().unwrap(),
        &[],
    )
}

#[test]
fn combined_and_json_are_line_safe_and_private() {
    assert_eq!(
        escaped(b"quote\" slash\\\n\xFF"),
        "quote\\x22 slash\\x5C\\x0A\\xFF"
    );
    let request = Request::builder()
        .uri("/file?q=1")
        .header("user-agent", "quote\"slash\\")
        .header("authorization", "SECRET")
        .header("cookie", "PRIVATE")
        .body(Body::from("BODY"))
        .unwrap();
    let value = Record::new(&request, "127.0.0.1".parse().unwrap(), &[]);
    let line = value.line(false);
    assert_eq!(line.lines().count(), 1);
    assert!(line.contains("127.0.0.1 - - ["));
    assert!(line.contains("\"GET /file?q=1 HTTP/1.1\" 499 0"));
    assert!(line.contains("quote\\x22slash\\x5C"));
    for secret in ["SECRET", "PRIVATE", "BODY"] {
        assert!(!line.contains(secret));
        assert!(!value.line(true).contains(secret));
    }
    let value: serde_json::Value = serde_json::from_str(&value.line(true)).unwrap();
    assert!(value["status"].is_number());
    assert!(value["body_bytes_sent"].is_number());
    assert!(value["remote_user"].is_null());
    assert!(value["http_referer"].is_null());
    let request = Request::builder()
        .header("user-agent", HeaderValue::from_bytes(&[0xff]).unwrap())
        .body(Body::empty())
        .unwrap();
    let value = Record::new(&request, "127.0.0.1".parse().unwrap(), &[]);
    assert!(value.line(false).contains("\"\\xFF\""));
    let json: serde_json::Value = serde_json::from_str(&value.line(true)).unwrap();
    assert_eq!(json["http_user_agent"], "\\xFF");
}

#[tokio::test]
async fn completion_is_exactly_once_for_full_and_dropped_bodies() {
    let (tx, mut rx) = tokio::sync::mpsc::channel(2);
    let completion = Completion::new(tx.clone().reserve_owned().await.unwrap(), record());
    let body = completion.body(Body::from("hello"), 200, None);
    assert_eq!(body.collect().await.unwrap().to_bytes(), "hello");
    let finished = rx.recv().await.unwrap();
    assert_eq!(finished.completion, "complete");
    assert_eq!(finished.body_bytes_sent, 5);
    let completion = Completion::new(tx.clone().reserve_owned().await.unwrap(), record());
    drop(completion.body(Body::from("not consumed"), 200, None));
    assert_eq!(rx.recv().await.unwrap().completion, "aborted");
    drop(Completion::new(
        tx.clone().reserve_owned().await.unwrap(),
        record(),
    ));
    let aborted = rx.recv().await.unwrap();
    assert_eq!(aborted.status, 499);
    assert_eq!(aborted.completion, "aborted");
    assert!(rx.try_recv().is_err());
}

struct FailingBody {
    sent: bool,
    truncated: bool,
}
impl http_body::Body for FailingBody {
    type Data = bytes::Bytes;
    type Error = io::Error;
    fn poll_frame(
        mut self: std::pin::Pin<&mut Self>,
        _: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Option<Result<http_body::Frame<Self::Data>, Self::Error>>> {
        std::task::Poll::Ready(if !self.sent {
            self.sent = true;
            Some(Ok(http_body::Frame::data(bytes::Bytes::from_static(
                b"abc",
            ))))
        } else if self.truncated {
            None
        } else {
            Some(Err(io::Error::other("read failed")))
        })
    }
}

#[tokio::test]
async fn read_error_and_premature_eof_keep_selected_status_and_count() {
    let (tx, mut rx) = tokio::sync::mpsc::channel(1);
    for truncated in [false, true] {
        let completion = Completion::new(tx.clone().reserve_owned().await.unwrap(), record());
        let body = completion.body(
            Body::new(FailingBody {
                sent: false,
                truncated,
            }),
            206,
            Some(6),
        );
        let result = body.collect().await;
        assert_eq!(result.is_err(), !truncated);
        let value = rx.recv().await.unwrap();
        assert_eq!(value.completion, "error");
        assert_eq!(value.status, 206);
        assert_eq!(value.body_bytes_sent, 3);
        assert!(rx.try_recv().is_err());
    }
}

struct GatedWriter(Arc<(Mutex<bool>, Condvar)>);
impl io::Write for GatedWriter {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let (lock, signal) = &*self.0;
        let mut ready = lock.lock().unwrap();
        while !*ready {
            ready = signal.wait(ready).unwrap();
        }
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[tokio::test]
async fn saturated_writer_backpressures_reservations_without_discarding() {
    let gate = Arc::new((Mutex::new(false), Condvar::new()));
    let logger = Logger::with_writer(GatedWriter(gate.clone()), true, Diagnostics::start(true), 2);
    logger.sender.send(record()).await.unwrap();
    // Wait until the writer has taken the first record and then fill its bounded queue.
    let a = logger.sender.clone().reserve_owned().await.unwrap();
    let b = logger.sender.clone().reserve_owned().await.unwrap();
    assert!(
        tokio::time::timeout(
            Duration::from_millis(50),
            logger.sender.clone().reserve_owned()
        )
        .await
        .is_err()
    );
    a.send(record());
    b.send(record());
    *gate.0.lock().unwrap() = true;
    gate.1.notify_one();
    drop(logger.sender);
    assert!(
        tokio::time::timeout(Duration::from_secs(3), logger.done)
            .await
            .unwrap()
            .unwrap()
    );
}

struct Broken;
impl io::Write for Broken {
    fn write(&mut self, _: &[u8]) -> io::Result<usize> {
        Err(io::ErrorKind::BrokenPipe.into())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[tokio::test]
async fn output_failure_is_fatal() {
    let logger = Logger::with_writer(Broken, true, Diagnostics::start(true), 2);
    logger.sender.send(record()).await.unwrap();
    tokio::time::timeout(Duration::from_secs(2), logger.failed.cancelled())
        .await
        .unwrap();
    assert!(!logger.done.await.unwrap());
}
