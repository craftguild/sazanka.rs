use axum::body::Body;
use bytes::Bytes;
use http_body::{Body as HttpBody, Frame, SizeHint};
use std::{
    io::Write,
    pin::Pin,
    task::{Context, Poll},
};
use tokio::sync::{mpsc, oneshot};
use tokio_util::sync::CancellationToken;

pub mod proxy;
pub mod record;
pub use record::Record;

#[derive(Clone)]
pub struct Diagnostics {
    sender: std::sync::mpsc::SyncSender<String>,
    json: bool,
}

impl Diagnostics {
    pub fn start(json: bool) -> Self {
        let (sender, receiver) = std::sync::mpsc::sync_channel::<String>(64);
        std::thread::spawn(move || {
            let stderr = std::io::stderr();
            let mut output = stderr.lock();
            for line in receiver {
                let _ = output.write_all(line.as_bytes());
            }
        });
        Self { sender, json }
    }

    pub fn event(&self, level: &str, event: &str, message: &str, fields: serde_json::Value) {
        let timestamp = time::OffsetDateTime::now_utc()
            .format(&time::format_description::well_known::Rfc3339)
            .expect("timestamp");
        let line = if self.json {
            let mut value = serde_json::json!({"timestamp": timestamp, "level": level, "event": event, "message": message});
            if let Some(map) = fields.as_object() {
                value.as_object_mut().unwrap().extend(map.clone());
            }
            value.to_string() + "\n"
        } else {
            format!("{timestamp} {level} {event}: {message} {fields}\n")
        };
        let _ = self.sender.try_send(line);
    }
}

pub struct Logger {
    pub sender: mpsc::Sender<Record>,
    pub done: oneshot::Receiver<bool>,
    pub failed: CancellationToken,
}

impl Logger {
    pub fn start(json: bool, diagnostics: Diagnostics) -> Self {
        Self::with_writer(std::io::stdout(), json, diagnostics, 256)
    }

    pub fn with_writer(
        mut output: impl Write + Send + 'static,
        json: bool,
        diagnostics: Diagnostics,
        capacity: usize,
    ) -> Self {
        let (sender, mut receiver) = mpsc::channel::<Record>(capacity);
        let (done_tx, done) = oneshot::channel();
        let failed = CancellationToken::new();
        let fatal = failed.clone();
        std::thread::spawn(move || {
            let mut success = true;
            while let Some(record) = receiver.blocking_recv() {
                if output
                    .write_all(record.line(json).as_bytes())
                    .and_then(|_| output.flush())
                    .is_err()
                {
                    diagnostics.event(
                        "error",
                        "stdout_failure",
                        "Access log output failed",
                        serde_json::json!({"reason": "write_failure"}),
                    );
                    fatal.cancel();
                    success = false;
                    break;
                }
            }
            if success && output.flush().is_err() {
                fatal.cancel();
                success = false;
            }
            let _ = done_tx.send(success);
        });
        Self {
            sender,
            done,
            failed,
        }
    }
}

pub struct Completion {
    permit: Option<mpsc::OwnedPermit<Record>>,
    pub record: Option<Record>,
}

impl Completion {
    pub fn new(permit: mpsc::OwnedPermit<Record>, record: Record) -> Self {
        Self {
            permit: Some(permit),
            record: Some(record),
        }
    }
    fn finish(&mut self, outcome: &'static str) {
        if let (Some(permit), Some(mut record)) = (self.permit.take(), self.record.take()) {
            record.completion = outcome;
            permit.send(record);
        }
    }
    pub fn body(mut self, body: Body, status: u16, length: Option<u64>) -> Body {
        self.record.as_mut().unwrap().status = status;
        let remaining = length.or_else(|| body.size_hint().exact());
        if body.is_end_stream() || remaining == Some(0) {
            self.finish("complete");
        }
        Body::new(LoggedBody {
            body,
            completion: self,
            remaining,
        })
    }
}

impl Drop for Completion {
    fn drop(&mut self) {
        self.finish("aborted");
    }
}

struct LoggedBody {
    body: Body,
    completion: Completion,
    remaining: Option<u64>,
}

impl HttpBody for LoggedBody {
    type Data = Bytes;
    type Error = axum::Error;
    fn poll_frame(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, Self::Error>>> {
        match Pin::new(&mut self.body).poll_frame(cx) {
            Poll::Ready(Some(Ok(frame))) => {
                if let (Some(data), Some(remaining)) = (frame.data_ref(), self.remaining.as_mut()) {
                    *remaining = remaining.saturating_sub(data.len() as u64);
                }
                if let (Some(data), Some(record)) =
                    (frame.data_ref(), self.completion.record.as_mut())
                {
                    record.body_bytes_sent += data.len() as u64;
                }
                // HTTP transports may stop polling at the exact Content-Length.
                if self.body.is_end_stream() || self.remaining == Some(0) {
                    self.completion.finish("complete");
                }
                Poll::Ready(Some(Ok(frame)))
            }
            Poll::Ready(Some(Err(error))) => {
                self.completion.finish("error");
                Poll::Ready(Some(Err(error)))
            }
            Poll::Ready(None) => {
                let outcome = if self.remaining.is_some_and(|remaining| remaining > 0) {
                    "error"
                } else {
                    "complete"
                };
                self.completion.finish(outcome);
                Poll::Ready(None)
            }
            Poll::Pending => Poll::Pending,
        }
    }
    fn is_end_stream(&self) -> bool {
        self.body.is_end_stream()
    }
    fn size_hint(&self) -> SizeHint {
        self.body.size_hint()
    }
}
