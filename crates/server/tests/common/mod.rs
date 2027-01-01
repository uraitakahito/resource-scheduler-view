//! 試験の道具: resource-scheduler-view の Router を直に呼ぶ。呼ぶ先（resource-scheduler）は、決めた答えを返す偽の物を process の中に
//! 立てる（[`Fake`]。`127.0.0.1:0` で待つ）。
// 試験ごとに使う物が違う。
#![allow(dead_code)]

pub mod resource_scheduler;

use std::net::SocketAddr;
use std::path::Path;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};
use std::time::Duration;

use axum::Router;
use axum::body::{Body, Bytes};
use axum::extract::Request;
use axum::http::{HeaderMap, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use http_body_util::BodyExt;
use serde_json::Value;
use tower::ServiceExt;

/// 既定の設定の Router。ただし聞く先は、だれも待っていない所（試験は、動いている resource-scheduler に聞かない）。
pub fn app() -> Router {
    app_on(NOWHERE)
}

/// 1 つの問い合わせにかけてよい長さを替えた Router。
pub fn app_timing(timeout: Duration) -> Router {
    resource_scheduler_view::app_with(resource_scheduler_view::Config {
        timeout,
        upstream: NOWHERE.to_owned(),
        ..resource_scheduler_view::Config::default()
    })
}

/// 許しの文（`/licenses/<名>`）を読む folder を替えた Router。
pub fn app_licenses(dir: &Path) -> Router {
    resource_scheduler_view::app_with(resource_scheduler_view::Config {
        licenses_dir: dir.to_owned(),
        upstream: NOWHERE.to_owned(),
        ..resource_scheduler_view::Config::default()
    })
}

pub async fn send(router: &Router, request: Request) -> (StatusCode, HeaderMap, String) {
    let response = router.clone().oneshot(request).await.unwrap();
    let (parts, body) = response.into_parts();
    let bytes = body.collect().await.unwrap().to_bytes();
    (
        parts.status,
        parts.headers,
        String::from_utf8_lossy(&bytes).into_owned(),
    )
}

/// host の browser からの `GET`。
pub fn get(path: &str) -> Request {
    with_host("GET", path, "127.0.0.1:8825")
}

pub fn with_host(method: &str, path: &str, host: &str) -> Request {
    Request::builder()
        .method(method)
        .uri(path)
        .header(header::HOST, host)
        .body(Body::empty())
        .unwrap()
}

/// 誤りの答えの型の名（header `X-Amzn-Errortype`）。
pub fn error_type(headers: &HeaderMap) -> &str {
    headers
        .get("x-amzn-errortype")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
}

/// 断る答えの形: 種類の header・JSON の本文・`message` の字・`code`（字の鍵）と `values`（差し込む値）。`message` と `code` を返す。
pub fn refused(headers: &HeaderMap, body: &str, kind: &str) -> (String, String) {
    assert_eq!(error_type(headers), kind, "{body}");
    assert_eq!(
        headers
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok()),
        Some("application/json"),
        "{body}"
    );
    let json: Value = serde_json::from_str(body).unwrap_or_else(|e| panic!("{e}: {body}"));
    let message = json["message"].as_str().unwrap_or_else(|| panic!("{body}"));
    let code = json["code"].as_str().unwrap_or_else(|| panic!("{body}"));
    assert!(json["values"].is_object(), "{body}");
    assert_eq!(json.as_object().unwrap().len(), 3, "{body}");
    (message.to_owned(), code.to_owned())
}

/// 決めた長さの間、何も届かない本文（送り手が本文を送り終えない形）。
pub struct Stalled(Pin<Box<tokio::time::Sleep>>);

impl Stalled {
    pub fn body(wait: Duration) -> Body {
        Body::new(Self(Box::pin(tokio::time::sleep(wait))))
    }
}

impl http_body::Body for Stalled {
    type Data = Bytes;
    type Error = std::convert::Infallible;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<http_body::Frame<Bytes>, Self::Error>>> {
        self.0.as_mut().poll(cx).map(|()| None)
    }
}

/// だれも待っていない所（番号 1 は、OS が空いた port として渡す帯の外なので、並ぶ試験の物が取ることは無い）。
pub const NOWHERE: &str = "http://127.0.0.1:1";

/// 聞く先を替えた Router（`upstream` は `http://<host>:<port>`）。
pub fn app_on(upstream: &str) -> Router {
    app_keeping(upstream, resource_scheduler_view::board::Keep::default())
}

/// 聞く先と、控える長さを替えた Router。
pub fn app_keeping(upstream: &str, keep: resource_scheduler_view::board::Keep) -> Router {
    resource_scheduler_view::app_with(resource_scheduler_view::Config {
        upstream: upstream.to_owned(),
        keep,
        ..resource_scheduler_view::Config::default()
    })
}

/// `GET` の答え（200 のはず）を、型 `T` で読む。
pub async fn read<T: serde::de::DeserializeOwned>(router: &Router, path: &str) -> T {
    let (status, _, body) = send(router, get(path)).await;
    assert_eq!(status, StatusCode::OK, "{path}: {body}");
    serde_json::from_str(&body).unwrap_or_else(|e| panic!("{path}: {e}: {body}"))
}

/// 偽の呼ぶ先が受けた要求 1 つ。
#[derive(Clone, Debug)]
pub struct Seen {
    pub method: String,
    /// path と引数。
    pub uri: String,
    pub headers: HeaderMap,
}

impl Seen {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.get(name).and_then(|v| v.to_str().ok())
    }

    /// 引数（`名=値` の組。受けた順）。
    pub fn query(&self) -> Vec<(String, String)> {
        let query = self.uri.split_once('?').map_or("", |(_, q)| q);
        query
            .split('&')
            .filter(|pair| !pair.is_empty())
            .map(|pair| {
                let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
                (name.to_owned(), value.to_owned())
            })
            .collect()
    }
}

/// 偽の呼ぶ先。127.0.0.1 の空いた port で待ち、受けた要求を残す。落とすと止まる。
pub struct Fake {
    addr: SocketAddr,
    seen: Arc<Mutex<Vec<Seen>>>,
    task: tokio::task::JoinHandle<()>,
}

impl Drop for Fake {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl Fake {
    /// この道で起こす。
    pub async fn start(routes: Router) -> Self {
        let seen: Arc<Mutex<Vec<Seen>>> = Arc::default();
        let record = seen.clone();
        let routes = routes.layer(middleware::from_fn(move |request: Request, next: Next| {
            record.lock().unwrap().push(Seen {
                method: request.method().to_string(),
                uri: request.uri().to_string(),
                headers: request.headers().clone(),
            });
            next.run(request)
        }));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let task = tokio::spawn(async move {
            axum::serve(listener, routes).await.unwrap();
        });
        Self { addr, seen, task }
    }

    /// 聞く先（`http://127.0.0.1:<port>`）。
    pub fn url(&self) -> String {
        format!("http://{}", self.addr)
    }

    /// 待っている port。
    pub fn port(&self) -> u16 {
        self.addr.port()
    }

    /// 受けた要求（受けた順）。
    pub fn seen(&self) -> Vec<Seen> {
        self.seen.lock().unwrap().clone()
    }
}

pub fn json(status: StatusCode, body: &str) -> Response {
    (
        status,
        [(header::CONTENT_TYPE, "application/json")],
        body.to_owned(),
    )
        .into_response()
}
