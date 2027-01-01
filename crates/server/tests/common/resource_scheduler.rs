//! 偽の resource-scheduler。読む操作 8 つに、決めた答えを返す。作り物の data。
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::Router;
use axum::extract::Request;
use axum::http::{HeaderName, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde_json::{Value, json};

use super::{Seen, json as answer};

/// 道 1 つの答え方。
#[derive(Clone, Debug)]
pub enum Reply {
    /// 200 と、この本文。
    Json(Value),
    /// 誤りの答え（状態と型の名）。
    Refuse(StatusCode, &'static str),
    /// この長さ待ってから、200 と空の本文。
    Stall(Duration),
}

/// 道（`/permits` など）ごとの答え方。試験の途中で替えられる。
#[derive(Clone, Debug)]
pub struct Answers(Arc<Mutex<HashMap<&'static str, Reply>>>);

/// 読む操作の道。
pub const PATHS: [&str; 8] = [
    "/state",
    "/lines",
    "/permits",
    "/runs",
    "/asks",
    "/notices",
    "/scope",
    "/records/history",
];

/// 時刻の字（2027-01-01 の `hh:mm:ss`）。
pub fn at(clock: &str) -> String {
    format!("2027-01-01T{clock}Z")
}

/// 上の時刻の、UNIX のミリ秒。
pub fn millis(clock: &str) -> i64 {
    let mut parts = clock.split(':').map(|p| p.parse::<i64>().unwrap());
    let (h, m, s) = (
        parts.next().unwrap(),
        parts.next().unwrap(),
        parts.next().unwrap(),
    );
    // 2027-01-01T00:00:00Z。
    (1_798_761_600 + h * 3600 + m * 60 + s) * 1000
}

pub fn state(load1: f64) -> Value {
    json!({
        "now": at("10:00:00"), "usable": true, "load1": load1, "cores": 10, "usedCores": 2.5, "memoryPressure": 1,
        "sources": [{"name": "host", "status": "fresh", "seconds": 12}, {"name": "process", "status": "missing"}],
        "containers": [{"name": "example.box", "cores": 0.5}],
        "processes": [{"name": "example-process", "cores": 1.25}],
    })
}

pub fn lines() -> Value {
    json!({"lines": {
        "maxMinutes": 60, "maxAheadHours": 24, "loadLimit": 50, "shortSeconds": 60, "shortWindowMinutes": 30,
        "shortCount": 3, "shortLoad": 20, "handLimit": 1, "runningMaxMinutes": 90, "lightMax": 2, "lightLoad": 20,
        "lightStopLoad": 40, "lightRunSeconds": 300, "maxRuns": 99, "per30Minutes": 30, "blenderRunSeconds": 600,
    }})
}

pub fn permit(id: i64, key: &str) -> Value {
    json!({
        "id": id, "key": key, "project": "example", "what": "見本の試験", "from": at("10:00:00"), "until": at("10:15:00"),
        "light": true, "raw": false, "holdsPushes": false, "kinds": ["cargo"], "runs": 3,
    })
}

pub fn run(id: &str, key: &str) -> Value {
    json!({
        "id": id, "key": key, "project": "example", "role": "software-engineer", "kind": "cargo", "mode": "permit",
        "at": at("10:01:00"), "permit": 7, "permitFrom": at("10:00:00"), "light": true,
        "worktree": "/work/example", "realWorktree": "/work/example", "dir": ".", "shape": "cargo test --locked",
        "print": "0123456789abcdef", "command": "cargo test --locked", "load1": 3.5, "pid": 4242,
        "idle": false, "stuck": false, "beat": at("10:01:30"),
    })
}

pub fn asked(id: &str, key: &str) -> Value {
    json!({
        "id": id, "key": key, "project": "example", "what": "見本の build", "minutes": 20, "light": false,
        "kinds": [], "state": "waiting", "keeper": true, "hold": "outside", "outside": ["notLight", "kind"],
        "load1": 4.0, "judgedAt": at("10:02:00"), "askedAt": at("10:01:50"), "seenAt": at("10:02:10"), "auto": false,
    })
}

pub fn scope() -> Value {
    json!({"auto": true, "scope": {
        "kinds": ["cargo", "vitest", "playwright"], "maxMinutes": 20, "maxRuns": 8, "maxPer30": 8, "loadBelow": 20,
        "pollSeconds": 30, "keeperWaitMinutes": 30,
    }})
}

/// 今から `minutes` 分前の時刻の字（過ぎた分は、今の時計から見た窓で絞られるので、今から決める）。
pub fn ago(minutes: i64) -> String {
    (time::OffsetDateTime::now_utc() - time::Duration::minutes(minutes))
        .replace_millisecond(0)
        .unwrap()
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap()
}

/// 過ぎた分の回 1 つ（`started` 分前に始まり、`ended` 分前に終わった）。
pub fn past_run(id: &str, started: i64, ended: i64) -> Value {
    json!({
        "id": id, "key": "member-b", "project": "example", "kind": "vitest", "mode": "short",
        "at": ago(started), "worktree": "/work/example", "dir": ".", "shape": "vitest run", "command": "vitest run",
        "ended": ago(ended), "endedHow": "end", "seconds": 20.5, "status": 0,
    })
}

pub fn history() -> Value {
    json!({
        "now": ago(0),
        "permits": [{
            "key": "member-b", "project": "example", "what": "済んだ試験", "from": ago(18), "until": ago(3),
            "removed": ago(8), "removedHow": "return",
        }],
        "runs": [past_run("run-0000-past", 15, 14)],
    })
}

impl Answers {
    /// どの道も、中身の在る答えを返す。
    pub fn full() -> Self {
        let now = at("10:00:00");
        let notice = json!({
            "id": 3, "kind": "runUnknown", "at": at("10:03:00"), "key": "member-a",
            "run": run("run-0000-0001", "member-a"),
        });
        let all = [
            ("/state", state(3.5)),
            ("/lines", lines()),
            (
                "/permits",
                json!({"now": now, "permits": [permit(7, "member-a")]}),
            ),
            (
                "/runs",
                json!({"now": now, "runs": [run("run-0000-0001", "member-a")]}),
            ),
            (
                "/asks",
                json!({"now": now, "asks": [asked("ask-0000-0001", "member-c")]}),
            ),
            ("/notices", json!({"now": now, "notices": [notice]})),
            ("/scope", scope()),
            ("/records/history", history()),
        ];
        Self(Arc::new(Mutex::new(
            all.into_iter()
                .map(|(path, body)| (path, Reply::Json(body)))
                .collect(),
        )))
    }

    /// 道 1 つの答え方を替える。
    pub fn set(&self, path: &'static str, reply: Reply) -> &Self {
        assert!(PATHS.contains(&path), "{path}");
        self.0.lock().unwrap().insert(path, reply);
        self
    }

    /// どの道の答え方も、これに替える。
    pub fn set_all(&self, reply: &Reply) -> &Self {
        for path in PATHS {
            self.set(path, reply.clone());
        }
        self
    }

    /// 偽の resource-scheduler の道。本物と同じく、`Host` が 127.0.0.1・localhost でなければ断る。
    pub fn routes(&self) -> Router {
        let answers = self.clone();
        Router::new().fallback(move |request: Request| {
            let answers = answers.clone();
            async move {
                let host = request
                    .headers()
                    .get(header::HOST)
                    .and_then(|v| v.to_str().ok());
                if let Some(refused) = host_refused(host) {
                    return refused;
                }
                if request.method() != "GET" {
                    return refusal(StatusCode::METHOD_NOT_ALLOWED, "MethodNotAllowed");
                }
                let reply = answers.0.lock().unwrap().get(request.uri().path()).cloned();
                match reply {
                    Some(Reply::Json(body)) => answer(StatusCode::OK, &body.to_string()),
                    Some(Reply::Refuse(status, kind)) => refusal(status, kind),
                    Some(Reply::Stall(wait)) => {
                        tokio::time::sleep(wait).await;
                        answer(StatusCode::OK, "{}")
                    }
                    None => refusal(StatusCode::NOT_FOUND, "UnknownOperationException"),
                }
            }
        })
    }
}

/// 呼ぶ先の誤りの答え。
pub fn refusal(status: StatusCode, kind: &'static str) -> Response {
    let body = json!({"message": "作り物の断り"}).to_string();
    (
        status,
        [
            (header::CONTENT_TYPE, "application/json"),
            (HeaderName::from_static("x-amzn-errortype"), kind),
        ],
        body,
    )
        .into_response()
}

/// 本物と同じく、`Host` が 127.0.0.1・localhost（port は問わない）でなければ断る。断るなら、その答え。
pub fn host_refused(host: Option<&str>) -> Option<Response> {
    let name = host.map(|h| h.rsplit_once(':').map_or(h, |(name, _)| name));
    match name {
        Some("127.0.0.1" | "localhost") => None,
        _ => Some(refusal(StatusCode::FORBIDDEN, "Forbidden")),
    }
}

/// 受けた要求のうち、道 `path` への物の数。
pub fn count(seen: &[Seen], path: &str) -> usize {
    seen.iter()
        .filter(|s| s.uri.split('?').next() == Some(path))
        .count()
}
