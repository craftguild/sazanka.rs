use axum::{body::Body, http::Request};
use ipnet::IpNet;
use serde::Serialize;
use std::net::IpAddr;
use time::{OffsetDateTime, macros::format_description};

#[derive(Serialize, Debug)]
pub struct Record {
    pub remote_addr: String,
    pub remote_user: Option<String>,
    pub time_local: String,
    pub request: String,
    pub status: u16,
    pub body_bytes_sent: u64,
    pub http_referer: Option<String>,
    pub http_user_agent: Option<String>,
    pub peer_addr: String,
    pub client_ip_source: &'static str,
    pub completion: &'static str,
    #[serde(skip)]
    raw_referer: Option<Vec<u8>>,
    #[serde(skip)]
    raw_user_agent: Option<Vec<u8>>,
}

pub fn escaped(bytes: &[u8]) -> String {
    let mut out = String::new();
    for byte in bytes {
        if (32..=126).contains(byte) && !matches!(byte, b'"' | b'\\') {
            out.push(char::from(*byte));
        } else {
            use std::fmt::Write;
            write!(out, "\\x{byte:02X}").expect("string write");
        }
    }
    out
}

impl Record {
    pub fn new(request: &Request<Body>, peer: IpAddr, trusted: &[IpNet]) -> Self {
        let (client, source) = super::proxy::client(peer, trusted, request.headers());
        let header = |name| {
            request.headers().get(name).map(|value| {
                std::str::from_utf8(value.as_bytes())
                    .map(str::to_owned)
                    .unwrap_or_else(|_| escaped(value.as_bytes()))
            })
        };
        Self {
            remote_addr: client.to_string(),
            remote_user: None,
            time_local: OffsetDateTime::now_utc()
                .format(format_description!(
                    "[day]/[month repr:short]/[year]:[hour]:[minute]:[second] +0000"
                ))
                .expect("timestamp"),
            request: format!(
                "{} {} {:?}",
                request.method(),
                request.uri(),
                request.version()
            ),
            status: 499,
            body_bytes_sent: 0,
            http_referer: header("referer"),
            http_user_agent: header("user-agent"),
            peer_addr: peer.to_string(),
            client_ip_source: source,
            completion: "aborted",
            raw_referer: request
                .headers()
                .get("referer")
                .map(|value| value.as_bytes().to_vec()),
            raw_user_agent: request
                .headers()
                .get("user-agent")
                .map(|value| value.as_bytes().to_vec()),
        }
    }

    pub fn line(&self, json: bool) -> String {
        if json {
            serde_json::to_string(self).expect("record serialization") + "\n"
        } else {
            format!(
                "{} - - [{}] \"{}\" {} {} \"{}\" \"{}\"\n",
                self.remote_addr,
                self.time_local,
                escaped(self.request.as_bytes()),
                self.status,
                self.body_bytes_sent,
                self.raw_referer
                    .as_ref()
                    .map(|s| escaped(s))
                    .unwrap_or_else(|| "-".into()),
                self.raw_user_agent
                    .as_ref()
                    .map(|s| escaped(s))
                    .unwrap_or_else(|| "-".into())
            )
        }
    }
}
