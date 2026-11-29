use crate::{
    cli::Serve,
    filesystem::SafeRoot,
    logging::{Diagnostics, Logger},
    routing,
};
use axum::Extension;
use hyper::server::conn::http1;
use hyper_util::{rt::TokioIo, service::TowerToHyperService};
use serde_json::json;
use tokio::{
    net::TcpListener,
    signal::unix::{SignalKind, signal},
    task::JoinSet,
    time::{Duration, Instant, timeout_at},
};
use tokio_util::sync::CancellationToken;

pub async fn serve(options: Serve) -> bool {
    let diagnostics = Diagnostics::start(options.json);
    diagnostics.event(
        "info",
        "starting",
        "Opening document root and listener",
        json!({}),
    );
    let result = start(options, diagnostics.clone()).await;
    if let Err(error) = &result {
        diagnostics.event(
            "error",
            "startup_failure",
            "Server could not start",
            json!({"reason": error.to_string()}),
        );
    }
    let success = result.unwrap_or(false);
    diagnostics.event(
        if success { "info" } else { "error" },
        "exited",
        "Server exited",
        json!({"success": success}),
    );
    // Diagnostics are best effort on an independent writer and never block exit.
    tokio::time::sleep(Duration::from_millis(10)).await;
    success
}

async fn start(options: Serve, diagnostics: Diagnostics) -> std::io::Result<bool> {
    let mut interrupt = signal(SignalKind::interrupt())?;
    let mut terminate = signal(SignalKind::terminate())?;
    let path = options.document_root.clone();
    let root = tokio::task::spawn_blocking(move || SafeRoot::open(&path)).await??;
    let listener = TcpListener::bind((options.bind_host.as_str(), options.bind_port)).await?;
    let logger = Logger::start(options.json, diagnostics.clone());
    let app = routing::router(
        root,
        options.enable_index,
        options.trusted_proxy,
        logger.sender.clone(),
        diagnostics.clone(),
    );
    let draining = CancellationToken::new();
    let mut connections = JoinSet::new();
    diagnostics.event(
        "info",
        "serving",
        "Listening",
        json!({"listen_addr": listener.local_addr()?.to_string()}),
    );
    let mut success = true;
    let reason = loop {
        tokio::select! {
            _ = interrupt.recv() => break "SIGINT",
            _ = terminate.recv() => break "SIGTERM",
            _ = logger.failed.cancelled() => { success = false; break "stdout_failure"; }
            joined = connections.join_next(), if !connections.is_empty() => {
                if let Some(Err(error)) = joined && error.is_panic() {
                    success = false; break "connection_task_failure";
                }
            }
            accepted = listener.accept() => {
                let (stream, peer) = match accepted {
                    Ok(value) => value,
                    Err(error) => {
                        diagnostics.event("error", "accept_failure", "Listener failed", json!({"reason": error.to_string()}));
                        success = false; break "accept_failure";
                    }
                };
                let service = TowerToHyperService::new(app.clone().layer(Extension(peer)));
                let shutdown = draining.clone();
                connections.spawn(async move {
                    let connection = http1::Builder::new().serve_connection(TokioIo::new(stream), service);
                    tokio::pin!(connection);
                    tokio::select! {
                        _ = &mut connection => {},
                        _ = shutdown.cancelled() => {
                            connection.as_mut().graceful_shutdown();
                            let _ = connection.await;
                        }
                    }
                });
            }
        }
    };
    let drain_deadline = Instant::now() + Duration::from_secs(5);
    diagnostics.event(
        "info",
        "draining",
        "Stopping admission and draining responses",
        json!({"reason": reason}),
    );
    drop(listener);
    drop(app);
    draining.cancel();
    if timeout_at(drain_deadline, async {
        while connections.join_next().await.is_some() {}
    })
    .await
    .is_err()
    {
        diagnostics.event(
            "warn",
            "drain_deadline",
            "Aborting remaining responses",
            json!({}),
        );
        connections.abort_all();
        // Aborting cancels futures and drops their completion permits before flush.
        while connections.join_next().await.is_some() {}
    }
    drop(logger.sender);
    match timeout_at(
        drain_deadline.min(Instant::now()) + Duration::from_secs(1),
        logger.done,
    )
    .await
    {
        Ok(Ok(true)) => {}
        _ => {
            diagnostics.event(
                "error",
                "flush_failure",
                "Access log flush failed or exceeded its deadline",
                json!({}),
            );
            success = false;
        }
    }
    Ok(success && !logger.failed.is_cancelled())
}
