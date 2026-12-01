use super::{Kind, MAX_INPUT, MAX_OUTPUT, WORKER};
use axum::http::StatusCode;
use std::{fs::File, process::Stdio, sync::Arc, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    process::{Child, Command},
    sync::Semaphore,
};

#[derive(Clone)]
pub struct Generator(Arc<Semaphore>);

impl Default for Generator {
    fn default() -> Self {
        Self(Arc::new(Semaphore::new(1)))
    }
}

impl Generator {
    pub async fn generate(&self, input: File, kind: Kind) -> Result<Vec<u8>, StatusCode> {
        let _permit = self
            .0
            .clone()
            .try_acquire_owned()
            .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
        let executable = std::env::current_exe().map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        let child = Command::new(executable)
            .args([
                WORKER,
                match kind {
                    Kind::Image => "image",
                    Kind::Pdf => "pdf",
                },
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        supervise(input, child, Duration::from_secs(2)).await
    }
}

async fn supervise(
    input: File,
    mut child: Child,
    deadline: Duration,
) -> Result<Vec<u8>, StatusCode> {
    let mut stdin = child.stdin.take().expect("piped stdin");
    let stdout = child.stdout.take().expect("piped stdout");
    let result = tokio::time::timeout(deadline, async {
        let upload = async {
            let mut input = tokio::fs::File::from_std(input).take(MAX_INPUT + 1);
            tokio::io::copy(&mut input, &mut stdin)
                .await
                .map_err(|_| StatusCode::UNPROCESSABLE_ENTITY)?;
            stdin
                .shutdown()
                .await
                .map_err(|_| StatusCode::UNPROCESSABLE_ENTITY)?;
            // Pipes need their writer dropped to deliver EOF to the worker.
            drop(stdin);
            Ok::<_, StatusCode>(())
        };
        let download = async {
            let mut output = Vec::new();
            stdout
                .take(MAX_OUTPUT + 1)
                .read_to_end(&mut output)
                .await
                .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
            if output.len() as u64 > MAX_OUTPUT {
                return Err(StatusCode::PAYLOAD_TOO_LARGE);
            }
            Ok(output)
        };
        let wait = async {
            child
                .wait()
                .await
                .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
        };
        let (_, output, status) = tokio::try_join!(upload, download, wait)?;
        match status.code() {
            Some(0) if output.starts_with(b"\x89PNG\r\n\x1a\n") => Ok(output),
            Some(2) => Err(StatusCode::UNSUPPORTED_MEDIA_TYPE),
            Some(3) => Err(StatusCode::PAYLOAD_TOO_LARGE),
            _ => Err(StatusCode::UNPROCESSABLE_ENTITY),
        }
    })
    .await
    .unwrap_or(Err(StatusCode::GATEWAY_TIMEOUT));
    if result.is_err() {
        let _ = child.kill().await;
    }
    result
}

#[cfg(test)]
#[path = "../../tests/common/preview_supervisor.rs"]
mod tests;
