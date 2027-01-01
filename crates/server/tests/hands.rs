//! 手の卓（`/api/hands/…`）: 入れて起こした時だけ在る、resource-scheduler へ書く 3 つの操作の中継と、その守り。
//! 呼ぶ先は、偽の resource-scheduler（読む道は `common/resource_scheduler.rs`、書く 3 つの道はここ）。
// 試験の名は日本語で書く。
#![allow(non_snake_case)]
mod common;

use std::sync::{Arc, Mutex};

use axum::Router;
use axum::body::Body;
use axum::extract::{Path, Request, State};
use axum::http::{Method, StatusCode, header};
use axum::response::Response;
use axum::routing::{post, put};
use common::resource_scheduler::{Answers, count, host_refused};
use common::{Fake, NOWHERE, json, read, send};
use resource_scheduler_view_core::board::Board;
use resource_scheduler_view_core::hands::{AUTO, HEADER, HEADER_VALUE, SCOPE, take};
use serde_json::{Value, json};

const HOST: &str = "127.0.0.1:8825";
const ORIGIN: &str = "http://127.0.0.1:8825";

/// 偽の呼ぶ先が返す断り（状態・型の名・訳の字）。
type Refusal = (StatusCode, &'static str, &'static str);

/// 偽の呼ぶ先が受けた書く要求（method・path・本文）と、次に返す断り。
#[derive(Clone, Default)]
struct Writes {
    seen: Arc<Mutex<Vec<(String, String, Value)>>>,
    refuse: Arc<Mutex<Option<Refusal>>>,
}

impl Writes {
    fn seen(&self) -> Vec<(String, String, Value)> {
        self.seen.lock().unwrap().clone()
    }

    fn refuse(&self, status: StatusCode, kind: &'static str, message: &'static str) {
        *self.refuse.lock().unwrap() = Some((status, kind, message));
    }

    /// 書く要求を控え、断りが決めてあれば断り、無ければ `answer` を返す。
    async fn take(&self, request: Request, answer: fn(&Value) -> Value) -> Response {
        let host = request
            .headers()
            .get(header::HOST)
            .and_then(|v| v.to_str().ok());
        if let Some(refused) = host_refused(host) {
            return refused;
        }
        // 画面の server は、ブラウザの header を呼ぶ先へ渡さない。
        assert!(request.headers().get(header::ORIGIN).is_none());
        assert!(request.headers().get(HEADER).is_none());
        let method = request.method().to_string();
        let path = request.uri().path().to_owned();
        let bytes = axum::body::to_bytes(request.into_body(), 1 << 20)
            .await
            .unwrap();
        let body: Value = serde_json::from_slice(&bytes).unwrap();
        let reply = answer(&body);
        self.seen.lock().unwrap().push((method, path, body));
        match *self.refuse.lock().unwrap() {
            Some((status, kind, message)) => Response::builder()
                .status(status)
                .header("content-type", "application/json")
                .header("x-amzn-errortype", kind)
                .body(Body::from(json!({ "message": message }).to_string()))
                .unwrap(),
            None => json(StatusCode::OK, &reply.to_string()),
        }
    }

    /// 偽の resource-scheduler の道（読む道は全て読め、書く道は 3 つ）。
    fn routes(&self) -> Router {
        let read = Answers::full().routes();
        Router::new()
            .route(
                "/auto",
                put(|State(w): State<Writes>, request: Request| async move {
                    w.take(request, |body| json!({ "auto": body["on"] })).await
                }),
            )
            .route(
                "/notices/{id}/take",
                post(
                    |State(w): State<Writes>, Path(id): Path<i64>, request: Request| async move {
                        w.take(
                            request,
                            if id == 7 {
                                |_| json!({ "taken": true })
                            } else {
                                |_| json!({ "taken": false })
                            },
                        )
                        .await
                    },
                ),
            )
            .with_state(self.clone())
            // `/scope` は読む道（GET）も在るので、method で分ける。
            .fallback({
                let writes = self.clone();
                move |request: Request| {
                    let (writes, read) = (writes.clone(), read.clone());
                    async move {
                        if request.method() == Method::PUT && request.uri().path() == "/scope" {
                            return writes
                                .take(request, |body| json!({ "scope": body["scope"] }))
                                .await;
                        }
                        tower::ServiceExt::oneshot(read, request).await.unwrap()
                    }
                }
            })
    }
}

/// 手の卓を入れた（`hands`）Router。
fn app(upstream: &str, hands: bool) -> Router {
    resource_scheduler_view::app_with(resource_scheduler_view::Config {
        upstream: upstream.to_owned(),
        hands,
        ..resource_scheduler_view::Config::default()
    })
}

/// 画面が送る形の書く要求（`Host`・自分の `Origin`・画面の header・JSON の本文）。
fn pressed(method: &str, path: &str, body: &Value) -> axum::http::request::Builder {
    let _ = body;
    Request::builder()
        .method(method)
        .uri(path)
        .header(header::HOST, HOST)
        .header(header::ORIGIN, ORIGIN)
        .header(HEADER, HEADER_VALUE)
        .header(header::CONTENT_TYPE, "application/json")
}

fn press(method: &str, path: &str, body: &Value) -> Request {
    pressed(method, path, body)
        .body(Body::from(body.to_string()))
        .unwrap()
}

fn signed() -> Value {
    json!({ "by": "member-a", "why": "作り物の訳" })
}

fn auto(on: bool) -> Value {
    json!({ "on": on, "by": "member-a", "why": "作り物の訳" })
}

fn scope() -> Value {
    json!({
        "scope": {
            "kinds": ["cargo", "vitest"], "maxMinutes": 30, "maxRuns": 6, "maxPer30": 6,
            "loadBelow": 20, "pollSeconds": 60, "keeperWaitMinutes": 30,
        },
        "by": "member-a",
        "why": "作り物の訳",
    })
}

fn reason(body: &str) -> Value {
    serde_json::from_str::<Value>(body).unwrap()["reason"].clone()
}

#[tokio::test]
async fn 切の時は_書く道が無く_画面にも切と出す() {
    let writes = Writes::default();
    let fake = Fake::start(writes.routes()).await;
    let app = app(&fake.url(), false);
    for (method, path, body) in [
        ("PUT", AUTO.to_owned(), auto(false)),
        ("PUT", SCOPE.to_owned(), scope()),
        ("POST", take(7), signed()),
    ] {
        // 画面と同じ形の要求でも、Origin の付いた書く要求として断る。
        let (status, _, text) = send(&app, press(method, &path, &body)).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{method} {path}: {text}");
        assert!(text.contains("errors.origin"), "{text}");
        // Origin の無い要求（shell の素の要求）は 405。
        let bare = Request::builder()
            .method(method)
            .uri(&path)
            .header(header::HOST, HOST)
            .header(HEADER, HEADER_VALUE)
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()))
            .unwrap();
        let (status, _, text) = send(&app, bare).await;
        assert_eq!(
            status,
            StatusCode::METHOD_NOT_ALLOWED,
            "{method} {path}: {text}"
        );
    }
    assert!(writes.seen().is_empty());
    let health: Value = read(&app, "/healthz").await;
    assert_eq!(health["hands"], "off");
    let board: Board = read(&app, "/api/board").await;
    assert!(!board.hands);
}

#[tokio::test]
async fn 入の時は_3_つの操作を_名を付けて中継する() {
    let writes = Writes::default();
    let fake = Fake::start(writes.routes()).await;
    let app = app(&fake.url(), true);

    let (status, headers, body) = send(&app, press("PUT", AUTO, &auto(false))).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(headers.get("content-type").unwrap(), "application/json");
    assert_eq!(body, "{}");

    let (status, _, body) = send(&app, press("PUT", SCOPE, &scope())).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body, "{}");

    let (status, _, body) = send(&app, press("POST", &take(7), &signed())).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body, r#"{"taken":true}"#);
    // もう受け取ってあった・知らない番号は、通るが偽。
    let (status, _, body) = send(&app, press("POST", &take(8), &signed())).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body, r#"{"taken":false}"#);

    // 呼ぶ先には、名を `view:<名>` にして届く（訳は届けない。画面の server の記録に残す）。
    assert_eq!(
        writes.seen(),
        vec![
            (
                "PUT".to_owned(),
                "/auto".to_owned(),
                json!({ "on": false, "by": "view:member-a" })
            ),
            (
                "PUT".to_owned(),
                "/scope".to_owned(),
                json!({ "scope": scope()["scope"], "by": "view:member-a" })
            ),
            (
                "POST".to_owned(),
                "/notices/7/take".to_owned(),
                json!({ "by": "view:member-a" })
            ),
            (
                "POST".to_owned(),
                "/notices/8/take".to_owned(),
                json!({ "by": "view:member-a" })
            ),
        ]
    );
    let health: Value = read(&app, "/healthz").await;
    assert_eq!(health["hands"], "on");
    let board: Board = read(&app, "/api/board").await;
    assert!(board.hands);
}

#[tokio::test]
async fn 入でも_条件が_1_つでも欠けた要求は_403_で_呼ぶ先に届かない() {
    let writes = Writes::default();
    let fake = Fake::start(writes.routes()).await;
    let app = app(&fake.url(), true);
    let body = auto(false);
    let base = || {
        Request::builder()
            .method("PUT")
            .uri(AUTO)
            .header(header::HOST, HOST)
    };
    let text = body.to_string();
    let requests = vec![
        (
            "Origin が無い",
            base()
                .header(HEADER, HEADER_VALUE)
                .header(header::CONTENT_TYPE, "application/json"),
        ),
        (
            "ほかの site の Origin",
            base()
                .header(header::ORIGIN, "http://example.com")
                .header(HEADER, HEADER_VALUE)
                .header(header::CONTENT_TYPE, "application/json"),
        ),
        (
            "口の違う Origin",
            base()
                .header(header::ORIGIN, "http://127.0.0.1:9999")
                .header(HEADER, HEADER_VALUE)
                .header(header::CONTENT_TYPE, "application/json"),
        ),
        (
            "名の違う Origin",
            base()
                .header(header::ORIGIN, "http://localhost:8825")
                .header(HEADER, HEADER_VALUE)
                .header(header::CONTENT_TYPE, "application/json"),
        ),
        (
            "https の Origin",
            base()
                .header(header::ORIGIN, "https://127.0.0.1:8825")
                .header(HEADER, HEADER_VALUE)
                .header(header::CONTENT_TYPE, "application/json"),
        ),
        (
            "Origin が null",
            base()
                .header(header::ORIGIN, "null")
                .header(HEADER, HEADER_VALUE)
                .header(header::CONTENT_TYPE, "application/json"),
        ),
        (
            "画面の header が無い",
            base()
                .header(header::ORIGIN, ORIGIN)
                .header(header::CONTENT_TYPE, "application/json"),
        ),
        (
            "画面の header の値が違う",
            base()
                .header(header::ORIGIN, ORIGIN)
                .header(HEADER, "x")
                .header(header::CONTENT_TYPE, "application/json"),
        ),
        (
            "本文の型が無い",
            base()
                .header(header::ORIGIN, ORIGIN)
                .header(HEADER, HEADER_VALUE),
        ),
        (
            "本文の型が form",
            base()
                .header(header::ORIGIN, ORIGIN)
                .header(HEADER, HEADER_VALUE)
                .header(header::CONTENT_TYPE, "text/plain"),
        ),
    ];
    for (what, request) in requests {
        let request = request.body(Body::from(text.clone())).unwrap();
        let (status, headers, body) = send(&app, request).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{what}: {body}");
        let (message, code) = common::refused(&headers, &body, "Forbidden");
        assert_eq!(
            message, "手の卓は、この画面から押した時だけ受ける",
            "{what}"
        );
        assert_eq!(code, "errors.hands", "{what}");
    }
    // Host が外の名なら、手の卓より先に断る。
    let outside = Request::builder()
        .method("PUT")
        .uri(AUTO)
        .header(header::HOST, "example.com")
        .header(header::ORIGIN, "http://example.com")
        .header(HEADER, HEADER_VALUE)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(text.clone()))
        .unwrap();
    let (status, _, body) = send(&app, outside).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert!(body.contains("errors.host"), "{body}");
    assert!(writes.seen().is_empty());
    // 本文の型に charset が付いていても通る。
    let request = base()
        .header(header::ORIGIN, ORIGIN)
        .header(HEADER, HEADER_VALUE)
        .header(header::CONTENT_TYPE, "application/json; charset=utf-8")
        .body(Body::from(text))
        .unwrap();
    assert_eq!(send(&app, request).await.0, StatusCode::OK);
    assert_eq!(writes.seen().len(), 1);
}

#[tokio::test]
async fn 入でも_3_つのほかの書く要求は受けない() {
    let writes = Writes::default();
    let fake = Fake::start(writes.routes()).await;
    let app = app(&fake.url(), true);
    for (method, path) in [
        ("POST", AUTO),
        ("DELETE", SCOPE),
        ("PATCH", AUTO),
        ("PUT", "/api/hands/notices/7/take"),
        ("POST", "/api/hands/notices/x/take"),
        ("POST", "/api/hands/permits"),
        ("PUT", "/api/hands/lines"),
        ("PUT", "/api/hands/manual"),
        ("DELETE", "/api/hands/permits/1"),
        ("PUT", "/api/board"),
        ("POST", "/"),
    ] {
        let (status, _, body) = send(&app, press(method, path, &auto(false))).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{method} {path}: {body}");
        assert!(body.contains("errors.origin"), "{method} {path}: {body}");
    }
    assert!(writes.seen().is_empty());
}

#[tokio::test]
async fn 名と訳と数の形が違えば_呼ぶ先に届く前に_400_で断る() {
    let writes = Writes::default();
    let fake = Fake::start(writes.routes()).await;
    let app = app(&fake.url(), true);
    let name = json!({ "key": "hands-name", "values": { "n": 40 } });
    let why = json!({ "key": "hands-why", "values": { "n": 200 } });
    let body = json!({ "key": "hands-body" });
    let mut zero = scope();
    zero["scope"]["maxRuns"] = json!(0);
    let mut kinds = scope();
    kinds["scope"]["kinds"] = json!([]);
    let mut negative = scope();
    negative["scope"]["loadBelow"] = json!(-1);
    let mut extra = auto(true);
    extra["minutes"] = json!(60);
    let cases = vec![
        (
            "PUT",
            AUTO.to_owned(),
            json!({ "on": true, "by": "", "why": "x" }),
            name.clone(),
        ),
        (
            "PUT",
            AUTO.to_owned(),
            json!({ "on": true, "by": "a", "why": "  " }),
            why.clone(),
        ),
        (
            "PUT",
            AUTO.to_owned(),
            json!({ "on": true, "by": "a" }),
            body.clone(),
        ),
        (
            "PUT",
            AUTO.to_owned(),
            json!({ "on": "yes", "by": "a", "why": "x" }),
            body.clone(),
        ),
        ("PUT", AUTO.to_owned(), extra, body.clone()),
        (
            "PUT",
            SCOPE.to_owned(),
            zero,
            json!({ "key": "hands-scope-number", "values": { "n": 100_000 } }),
        ),
        (
            "PUT",
            SCOPE.to_owned(),
            kinds,
            json!({ "key": "hands-scope-kinds" }),
        ),
        ("PUT", SCOPE.to_owned(), negative, body.clone()),
        ("POST", take(7), json!({ "by": "a\nb", "why": "x" }), name),
        (
            "POST",
            take(7),
            json!({ "by": "a", "why": "x".repeat(201) }),
            why,
        ),
    ];
    for (method, path, sent, expected) in cases {
        let (status, headers, text) = send(&app, press(method, &path, &sent)).await;
        assert_eq!(
            status,
            StatusCode::BAD_REQUEST,
            "{method} {path} {sent}: {text}"
        );
        assert_eq!(headers.get("content-type").unwrap(), "application/json");
        assert_eq!(reason(&text), expected, "{method} {path} {sent}");
    }
    // JSON でない本文。
    let broken = pressed("PUT", AUTO, &Value::Null)
        .body(Body::from("{"))
        .unwrap();
    let (status, _, text) = send(&app, broken).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{text}");
    assert_eq!(reason(&text), body);
    assert!(writes.seen().is_empty());
}

#[tokio::test]
async fn 呼ぶ先が断った訳は_そのまま返し_届かなければ_502() {
    let writes = Writes::default();
    let fake = Fake::start(writes.routes()).await;
    let app = app(&fake.url(), true);
    // resource-scheduler の断り（4xx と訳の字）は、状態と字をそのまま返す。
    writes.refuse(
        StatusCode::CONFLICT,
        "ManualMode",
        "作り物の断り: 手の道の間",
    );
    for (method, path, body) in [
        ("PUT", AUTO.to_owned(), auto(true)),
        ("PUT", SCOPE.to_owned(), scope()),
        ("POST", take(7), signed()),
    ] {
        let (status, _, text) = send(&app, press(method, &path, &body)).await;
        assert_eq!(status, StatusCode::CONFLICT, "{method} {path}: {text}");
        assert_eq!(reason(&text), json!("作り物の断り: 手の道の間"));
    }
    writes.refuse(
        StatusCode::BAD_REQUEST,
        "ValidationException",
        "作り物の断り: 値が線の外",
    );
    let (status, _, text) = send(&app, press("PUT", SCOPE, &scope())).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{text}");
    assert_eq!(reason(&text), json!("作り物の断り: 値が線の外"));
    // 5xx は、呼ぶ先の字を出さずに 502 と決まった訳。
    writes.refuse(
        StatusCode::INTERNAL_SERVER_ERROR,
        "InternalFailure",
        "中の字",
    );
    let (status, _, text) = send(&app, press("PUT", AUTO, &auto(true))).await;
    assert_eq!(status, StatusCode::BAD_GATEWAY, "{text}");
    assert_eq!(
        reason(&text),
        json!({ "key": "upstream-returned", "values": { "status": 500 } })
    );
    // だれも待っていない所。
    let app = self::app(NOWHERE, true);
    let (status, _, text) = send(&app, press("PUT", AUTO, &auto(true))).await;
    assert_eq!(status, StatusCode::BAD_GATEWAY, "{text}");
    assert_eq!(reason(&text), json!({ "key": "upstream-unreachable" }));
}

#[tokio::test]
async fn 書いた後は控えを捨て_次の答えで読み直す() {
    let writes = Writes::default();
    let fake = Fake::start(writes.routes()).await;
    let app = app(&fake.url(), true);
    let _: Board = read(&app, "/api/board").await;
    let _: Board = read(&app, "/api/board").await;
    let reads = |fake: &Fake| {
        fake.seen()
            .iter()
            .filter(|s| s.method == "GET" && s.uri == "/scope")
            .count()
    };
    // 控えが新しい間は、読み直さない。
    assert_eq!(reads(&fake), 1);
    assert_eq!(count(&fake.seen(), "/permits"), 1);
    assert_eq!(
        send(&app, press("PUT", AUTO, &auto(false))).await.0,
        StatusCode::OK
    );
    let _: Board = read(&app, "/api/board").await;
    assert_eq!(reads(&fake), 2);
    // 断られた時は、控えを捨てない。
    writes.refuse(StatusCode::CONFLICT, "ManualMode", "作り物の断り");
    assert_eq!(
        send(&app, press("PUT", AUTO, &auto(true))).await.0,
        StatusCode::CONFLICT
    );
    let _: Board = read(&app, "/api/board").await;
    assert_eq!(reads(&fake), 2);
}
