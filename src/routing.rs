use crate::{
    filesystem::{Node, SafeRoot, is_unavailable, url},
    index,
    logging::{Completion, Diagnostics, Record},
};
use axum::{
    Extension, Router,
    body::Body,
    extract::State,
    http::{Method, Request, Response, StatusCode, header},
};
use ipnet::IpNet;
use serde_json::json;
use std::net::SocketAddr;
use tokio::sync::mpsc;
use tower_http::services::ServeDir;

#[derive(Clone)]
struct App {
    root: SafeRoot,
    enable_index: bool,
    trusted: Vec<IpNet>,
    logs: mpsc::Sender<Record>,
    diagnostics: Diagnostics,
}

pub fn router(
    root: SafeRoot,
    enable_index: bool,
    trusted: Vec<IpNet>,
    logs: mpsc::Sender<Record>,
    diagnostics: Diagnostics,
) -> Router {
    Router::new().fallback(handle).with_state(App {
        root,
        enable_index,
        trusted,
        logs,
        diagnostics,
    })
}

async fn handle(
    State(app): State<App>,
    Extension(peer): Extension<SocketAddr>,
    request: Request<Body>,
) -> Response<Body> {
    let Ok(permit) = app.logs.clone().reserve_owned().await else {
        return error(StatusCode::SERVICE_UNAVAILABLE);
    };
    let record = Record::new(&request, peer.ip(), &app.trusted);
    let completion = Completion::new(permit, record);
    let head = request.method() == Method::HEAD;
    let mut response = dispatch(&app, request).await;
    if head {
        *response.body_mut() = Body::empty();
    }
    let (parts, body) = response.into_parts();
    let status = parts.status.as_u16();
    let length = parts
        .headers
        .get(header::CONTENT_LENGTH)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse().ok());
    Response::from_parts(parts, completion.body(body, status, length))
}

async fn dispatch(app: &App, mut request: Request<Body>) -> Response<Body> {
    if request.method() != Method::GET && request.method() != Method::HEAD {
        let mut response = error(StatusCode::METHOD_NOT_ALLOWED);
        response
            .headers_mut()
            .insert(header::ALLOW, "GET, HEAD".parse().unwrap());
        return response;
    }
    let components = match url::decode(request.uri().path()) {
        Ok(parts) => parts,
        Err(status) => return error(status),
    };
    let root = app.root.clone();
    let parts = components.clone();
    let node = match tokio::task::spawn_blocking(move || root.resolve(&parts)).await {
        Ok(Ok(node)) => node,
        Ok(Err(error)) => return fs_error(app, error),
        Err(error) => return fs_error(app, std::io::Error::other(error)),
    };
    if let Node::Directory(dir) = node {
        if !request.uri().path().ends_with('/') {
            let mut location = url::directory(&components);
            if let Some(query) = request.uri().query() {
                location.push('?');
                location.push_str(query);
            }
            let mut response = error(StatusCode::PERMANENT_REDIRECT);
            response
                .headers_mut()
                .insert(header::LOCATION, location.parse().expect("encoded path"));
            return response;
        }
        let index =
            tokio::task::spawn_blocking(move || match SafeRoot::child(&dir, "index.html") {
                Ok(Node::File(_)) => Ok((true, dir)),
                Ok(Node::Directory(_)) => Ok((false, dir)),
                Err(error) if is_unavailable(&error) => Ok((false, dir)),
                Err(error) => Err(error),
            })
            .await;
        let dir = match index {
            Ok(Ok((true, _))) => {
                let uri = format!("{}index.html", url::directory(&components));
                *request.uri_mut() = uri.parse().expect("encoded index path");
                return file(app, request).await;
            }
            Ok(Ok((false, dir))) => dir,
            Ok(Err(error)) => return fs_error(app, error),
            Err(error) => return fs_error(app, std::io::Error::other(error)),
        };
        if !app.enable_index {
            return error(StatusCode::FORBIDDEN);
        }
        return match tokio::task::spawn_blocking(move || index::render(dir, &components)).await {
            Ok(Ok(html)) => Response::builder()
                .status(StatusCode::OK)
                .header(header::CONTENT_TYPE, "text/html; charset=utf-8")
                .header(header::CONTENT_LENGTH, html.len())
                .header(header::CACHE_CONTROL, "no-store")
                .header("Content-Security-Policy", index::csp())
                .body(Body::from(html))
                .unwrap(),
            Ok(Err(error)) => fs_error(app, error),
            Err(error) => fs_error(app, std::io::Error::other(error)),
        };
    }
    file(app, request).await
}

async fn file(app: &App, request: Request<Body>) -> Response<Body> {
    let mut service = ServeDir::with_backend("", app.root.clone())
        .append_index_html_on_directories(false)
        .redirect_to_trailing_slash(false)
        .html_as_default_extension(false)
        .ignore_multi_range_requests(true);
    match service.try_call(request).await {
        Ok(response)
            if response.status().is_client_error() || response.status().is_server_error() =>
        {
            let (mut parts, _) = response.into_parts();
            let replacement = error(parts.status);
            for (key, value) in replacement.headers() {
                parts.headers.insert(key.clone(), value.clone());
            }
            Response::from_parts(parts, replacement.into_body())
        }
        Ok(response) => response.map(Body::new),
        Err(error) => fs_error(app, error),
    }
}

fn fs_error(app: &App, failure: std::io::Error) -> Response<Body> {
    if is_unavailable(&failure) {
        error(StatusCode::NOT_FOUND)
    } else {
        app.diagnostics.event(
            "error",
            "filesystem_failure",
            "Filesystem operation failed",
            json!({"reason": failure.to_string()}),
        );
        error(StatusCode::INTERNAL_SERVER_ERROR)
    }
}

fn error(status: StatusCode) -> Response<Body> {
    let text = format!(
        "{}\n",
        status.canonical_reason().unwrap_or("Request failed")
    );
    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, "text/plain; charset=utf-8")
        .header(header::CONTENT_LENGTH, text.len())
        .body(Body::from(text))
        .unwrap()
}
