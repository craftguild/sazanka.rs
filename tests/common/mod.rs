#![allow(dead_code)]

use serde_json::Value;
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpStream,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::mpsc,
    time::{Duration, Instant},
};

pub fn binary() -> PathBuf {
    std::env::var_os("SAZANKA_BIN")
        .or_else(|| std::env::var_os("CRAFTGUILD_OUTPUT"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_BIN_EXE_sazanka")))
}

pub struct Server {
    pub child: Child,
    pub address: String,
    pub logs: mpsc::Receiver<Value>,
    pub diagnostics: mpsc::Receiver<Value>,
}

impl Server {
    pub fn start(root: &Path, args: &[&str]) -> Self {
        Self::start_output(root, args, Stdio::piped())
    }

    pub fn start_output(root: &Path, args: &[&str], stdout: Stdio) -> Self {
        let mut child = Command::new(binary())
            .args(["serve", "--document-root"])
            .arg(root)
            .args(["--bind-host", "127.0.0.1", "--bind-port", "0", "--json"])
            .args(args)
            .stdout(stdout)
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let (log_tx, logs) = mpsc::channel();
        if let Some(stdout) = child.stdout.take() {
            std::thread::spawn(move || {
                for line in BufReader::new(stdout).lines() {
                    let Ok(line) = line else {
                        break;
                    };
                    let record = serde_json::from_str(&line).expect("JSON access record");
                    let _ = log_tx.send(record);
                }
            });
        }
        let (tx, diagnostics) = mpsc::channel();
        let stderr = child.stderr.take().unwrap();
        std::thread::spawn(move || {
            for line in BufReader::new(stderr).lines() {
                let Ok(line) = line else {
                    break;
                };
                let _ = tx.send(serde_json::from_str::<Value>(&line).expect("JSON diagnostic"));
            }
        });
        let address = loop {
            let line = diagnostics
                .recv_timeout(Duration::from_secs(10))
                .expect("startup diagnostic");
            if line["event"] == "serving" {
                break line["listen_addr"].as_str().unwrap().to_owned();
            }
            assert_ne!(line["event"], "startup_failure", "{line}");
        };
        Self {
            child,
            address,
            logs,
            diagnostics,
        }
    }

    pub fn url(&self, path: &str) -> String {
        format!("http://{}{path}", self.address)
    }
    pub fn record(&self) -> Value {
        self.logs
            .recv_timeout(Duration::from_secs(5))
            .expect("completion record")
    }
    pub fn signal(&self, name: &str) {
        assert!(
            Command::new("kill")
                .args([name, &self.child.id().to_string()])
                .status()
                .unwrap()
                .success()
        );
    }
    pub fn wait(&mut self) -> std::process::ExitStatus {
        let deadline = Instant::now() + Duration::from_secs(9);
        loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                return status;
            }
            assert!(
                Instant::now() < deadline,
                "server failed to exit; diagnostics: {:?}",
                self.diagnostics.try_iter().collect::<Vec<_>>()
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    pub fn raw(&self, path: &str) -> String {
        let mut stream = TcpStream::connect(&self.address).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        write!(
            stream,
            "GET {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n"
        )
        .unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).unwrap();
        response
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        if self.child.try_wait().ok().flatten().is_none() {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}
