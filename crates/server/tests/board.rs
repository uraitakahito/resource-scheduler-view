//! 画面が読むパス（`GET /api/board`）。呼ぶ先は、偽の resource-scheduler（`common/resource_scheduler.rs`）。
// 試験の名は日本語で書く。
#![allow(non_snake_case)]
mod common;

use std::time::{Duration, Instant};

use axum::body::Body;
use axum::extract::Request;
use axum::http::StatusCode;
use common::resource_scheduler::{
    Answers, PATHS, Reply, ago, at, count, millis, past_run, permit, state,
};
use common::{Fake, NOWHERE, app_keeping, app_on, get, read, send};
use resource_scheduler_view::board::Keep;
use resource_scheduler_view_core::board::{Board, PAST_LOOKBACK_MILLIS, PAST_WINDOW_MILLIS};
use resource_scheduler_view_core::section::Section;
use resource_scheduler_view_core::text::Text;
use serde_json::json;

const API: &str = "/api/board";

/// 見回りが試験の数えを乱さない長さ（今の状態を読む間を、試験より長くする）。
fn quiet() -> Keep {
    Keep {
        state: Duration::from_secs(3600),
        ..Keep::default()
    }
}

/// どの節も同じ訳で読めなかったか。
fn all_failed(board: &Board, why: &Text) {
    assert_eq!(board.state.failed(), Some(why));
    assert_eq!(board.lines.failed(), Some(why));
    assert_eq!(board.permits.failed(), Some(why));
    assert_eq!(board.runs.failed(), Some(why));
    assert_eq!(board.asks.failed(), Some(why));
    assert_eq!(board.notices.failed(), Some(why));
    assert_eq!(board.auto.failed(), Some(why));
    assert_eq!(board.past.failed(), Some(why));
    assert!(board.load.is_empty());
}

#[tokio::test]
async fn 全ての節を読み_画面の形で返す() {
    let fake = Fake::start(Answers::full().routes()).await;
    let app = app_keeping(&fake.url(), quiet());
    let before = Instant::now();
    let (status, headers, body) = send(&app, get(API)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        headers.get("content-type").unwrap(),
        "application/json",
        "{body}"
    );
    let board: Board = serde_json::from_str(&body).unwrap();
    assert!(before.elapsed() < Duration::from_secs(2));

    let state = board.state.ready().unwrap();
    assert_eq!(state.at, millis("10:00:00"));
    assert!(state.usable);
    assert_eq!(state.load1, Some(3.5));
    assert_eq!(state.cores, Some(10));
    assert_eq!(state.sources.len(), 2);
    assert_eq!(state.sources[1].status, "missing");
    assert_eq!(state.sources[1].seconds, None);
    assert_eq!(state.processes[0].name, "example-process");
    // load の点は、読めた今の状態から 1 つ（時刻は、読んだ時の時計）。
    assert_eq!(board.load.len(), 1);
    assert_eq!(board.load[0].load1, 3.5);
    assert!((board.as_of - board.load[0].at).abs() < 2000);

    let lines = board.lines.ready().unwrap();
    assert_eq!(
        (lines.max_minutes, lines.light_max, lines.load_limit),
        (60, 2, 50)
    );
    assert_eq!((lines.light_load, lines.light_stop_load), (20, 40));

    let permits = board.permits.ready().unwrap();
    assert_eq!(permits.len(), 1);
    assert_eq!(permits[0].id, Some(7));
    assert_eq!(permits[0].key, "member-a");
    assert_eq!(
        (permits[0].from, permits[0].until),
        (millis("10:00:00"), millis("10:15:00"))
    );
    assert!(permits[0].light);
    assert_eq!(permits[0].kinds, ["cargo"]);
    assert_eq!(permits[0].runs, Some(3));

    let runs = board.runs.ready().unwrap();
    assert_eq!(runs[0].id, "run-0000-0001");
    assert_eq!(
        (runs[0].kind.as_str(), runs[0].mode.as_str()),
        ("cargo", "permit")
    );
    assert_eq!(runs[0].permit, Some(7));
    assert_eq!(runs[0].permit_from, Some(millis("10:00:00")));
    assert_eq!(runs[0].shape, "cargo test --locked");
    assert_eq!(runs[0].beat, Some(millis("10:01:30")));
    assert_eq!(runs[0].ended, None);
    // 回の folder・命令の全文・process の番号は運ばない。
    for hidden in [
        "worktree",
        "/work/example",
        "command",
        "pid",
        "4242",
        "print",
    ] {
        assert!(!body.contains(hidden), "{hidden}: {body}");
    }

    let asks = board.asks.ready().unwrap();
    assert_eq!(asks[0].state, "waiting");
    assert_eq!(asks[0].hold.as_deref(), Some("outside"));
    assert_eq!(asks[0].outside, ["notLight", "kind"]);
    assert_eq!(asks[0].minutes, 20);

    let notices = board.notices.ready().unwrap();
    assert_eq!(notices[0].kind, "runUnknown");
    assert_eq!(notices[0].run.as_deref(), Some("run-0000-0001"));
    assert_eq!(notices[0].permit, None);

    let auto = board.auto.ready().unwrap();
    assert!(auto.on);
    assert_eq!(auto.kinds, ["cargo", "vitest", "playwright"]);
    assert_eq!((auto.max_minutes, auto.load_below), (20, 20));

    let past = board.past.ready().unwrap();
    assert_eq!(past.until - past.from, PAST_WINDOW_MILLIS);
    assert!((board.as_of - past.until).abs() < 2000);
    assert_eq!(past.permits[0].id, None);
    assert!(
        past.permits[0]
            .removed
            .is_some_and(|at| at > past.from && at < past.until)
    );
    assert_eq!(past.permits[0].removed_how.as_deref(), Some("return"));
    assert!(!past.permits[0].light);
    assert_eq!(past.runs[0].id, "run-0000-past");
    assert!(
        past.runs[0]
            .ended
            .is_some_and(|at| at > past.from && at < past.until)
    );
    assert_eq!(past.runs[0].seconds, Some(20.5));
    assert_eq!(past.runs[0].status, Some(0));

    // 読む操作 8 つを、1 度ずつ。
    let seen = fake.seen();
    for path in PATHS {
        assert_eq!(count(&seen, path), 1, "{path}");
    }
    assert!(seen.iter().all(|s| s.method == "GET"));
}

#[tokio::test]
async fn 聞く先の_host_が違っても_host_は_127_0_0_1_で送り_ブラウザの_header_は渡さない() {
    let fake = Fake::start(Answers::full().routes()).await;
    // 名で聞く（container の外から、名で届く時と同じ形）。
    let app = app_keeping(&format!("http://localhost:{}", fake.port()), quiet());
    let request = Request::builder()
        .uri(API)
        .header("host", "127.0.0.1:8825")
        .header("origin", "http://127.0.0.1:8825")
        .header("cookie", "example=1")
        .header("authorization", "Bearer example")
        .body(Body::empty())
        .unwrap();
    let (status, _, body) = send(&app, request).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let board: Board = serde_json::from_str(&body).unwrap();
    assert!(board.permits.ready().is_some(), "{body}");
    let seen = fake.seen();
    assert_eq!(seen.len(), 8);
    for s in &seen {
        assert_eq!(s.header("host"), Some("127.0.0.1"), "{}", s.uri);
        for name in ["origin", "cookie", "authorization", "referer"] {
            assert_eq!(s.header(name), None, "{name} {}", s.uri);
        }
    }
    // 過ぎた分は、RFC 3339 の時刻を引数で渡して読む。
    let history = seen
        .iter()
        .find(|s| s.uri.starts_with("/records/history"))
        .unwrap();
    let names: Vec<String> = history.query().into_iter().map(|(n, _)| n).collect();
    assert_eq!(names, ["from", "until"]);
}

#[tokio::test]
async fn 過ぎた分は_窓より前に始まった回も読み_窓に掛かる物だけを返す() {
    let answers = Answers::full();
    answers.set(
        "/records/history",
        Reply::Json(json!({
            "now": ago(0), "permits": [],
            "runs": [
                // 窓（直近 20 分）より前に始まり、窓の中で終わった。
                past_run("run-long-ended-inside", 45, 5),
                // 窓より前に終わった。
                past_run("run-ended-before", 60, 30),
                past_run("run-inside", 10, 9),
            ],
        })),
    );
    let fake = Fake::start(answers.routes()).await;
    let app = app_keeping(&fake.url(), quiet());
    let board: Board = read(&app, API).await;
    let past = board.past.ready().unwrap();
    let ids: Vec<_> = past.runs.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(ids, ["run-long-ended-inside", "run-inside"]);
    // 読む窓は、画面に出す窓（20 分）より 2 時間前から（resource-scheduler は、始まりが窓の中の回だけを返す）。
    let seen = fake.seen();
    let history = seen
        .iter()
        .find(|s| s.uri.starts_with("/records/history"))
        .unwrap();
    let time = |name: &str| {
        let (_, value) = history
            .query()
            .into_iter()
            .find(|(n, _)| n == name)
            .unwrap();
        let value = value.replace("%3A", ":");
        time::OffsetDateTime::parse(&value, &time::format_description::well_known::Rfc3339)
            .unwrap_or_else(|e| panic!("{e}: {value}"))
    };
    let asked = (time("until") - time("from")).whole_milliseconds();
    assert_eq!(asked, i128::from(PAST_WINDOW_MILLIS + PAST_LOOKBACK_MILLIS));
}

#[tokio::test]
async fn 控えが新しい間は_聞き直さない() {
    let answers = Answers::full();
    let fake = Fake::start(answers.routes()).await;
    let app = app_keeping(&fake.url(), quiet());
    let first: Board = read(&app, API).await;
    // 呼ぶ先の答えが替わっても、控えの間は前の答え。
    answers.set(
        "/permits",
        Reply::Json(json!({"now": at("10:00:05"), "permits": []})),
    );
    let second: Board = read(&app, API).await;
    assert_eq!(first.permits, second.permits);
    assert_eq!(fake.seen().len(), 8);
}

#[tokio::test]
async fn 控えは組ごとの長さで切れ_古い組だけを読み直す() {
    let answers = Answers::full();
    let fake = Fake::start(answers.routes()).await;
    let keep = Keep {
        fast: Duration::from_millis(50),
        ..quiet()
    };
    let app = app_keeping(&fake.url(), keep);
    let _: Board = read(&app, API).await;
    answers.set(
        "/permits",
        Reply::Json(
            json!({"now": at("10:00:05"), "permits": [permit(7, "member-a"), permit(8, "member-b")]}),
        ),
    );
    tokio::time::sleep(Duration::from_millis(80)).await;
    let board: Board = read(&app, API).await;
    assert_eq!(board.permits.ready().unwrap().len(), 2);
    let seen = fake.seen();
    // 5 秒の組（6 つ）は 2 度、線の値と今の状態は 1 度。
    for path in [
        "/permits",
        "/runs",
        "/asks",
        "/notices",
        "/scope",
        "/records/history",
    ] {
        assert_eq!(count(&seen, path), 2, "{path}");
    }
    assert_eq!(count(&seen, "/lines"), 1);
    assert_eq!(count(&seen, "/state"), 1);
}

#[tokio::test]
async fn 同時に来た問い合わせは_重ねて聞かない() {
    let fake = Fake::start(Answers::full().routes()).await;
    let app = app_keeping(&fake.url(), quiet());
    let (a, b, c) = tokio::join!(
        read::<Board>(&app, API),
        read::<Board>(&app, API),
        read::<Board>(&app, API)
    );
    assert_eq!(a.permits, b.permits);
    assert_eq!(b.permits, c.permits);
    assert_eq!(fake.seen().len(), 8);
}

#[tokio::test]
async fn 読めない節だけが訳を持ち_ほかの節は出す() {
    let answers = Answers::full();
    answers
        .set(
            "/runs",
            Reply::Refuse(StatusCode::SERVICE_UNAVAILABLE, "Unavailable"),
        )
        .set("/lines", Reply::Json(json!({})));
    let fake = Fake::start(answers.routes()).await;
    let app = app_keeping(&fake.url(), quiet());
    let (status, _, body) = send(&app, get(API)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let board: Board = serde_json::from_str(&body).unwrap();
    assert_eq!(
        board.runs,
        Section::Failed(Text::new("upstream-returned").with("status", 503))
    );
    // 線の値を、resource-scheduler がまだ受けていない。
    assert_eq!(board.lines, Section::Failed(Text::new("lines-not-set")));
    assert!(board.state.ready().is_some());
    assert!(board.permits.ready().is_some());
    assert!(board.asks.ready().is_some());
    assert!(board.notices.ready().is_some());
    assert!(board.auto.ready().is_some());
    assert!(board.past.ready().is_some());
    // 呼ぶ先の断りの文は、答えに出さない。
    assert!(!body.contains("作り物の断り"), "{body}");
    // 聞けなかった答えも控える（責め続けない）。
    let _: Board = read(&app, API).await;
    assert_eq!(count(&fake.seen(), "/runs"), 1);
}

#[tokio::test]
async fn つながらなければ_どの節も訳を持つ_200() {
    let app = app_on(NOWHERE);
    let board: Board = read(&app, API).await;
    all_failed(&board, &Text::new("upstream-unreachable"));
}

#[tokio::test]
async fn 遅ければ_待つ長さで切り_server_の上限の内に答える() {
    let answers = Answers::full();
    answers.set_all(&Reply::Stall(Duration::from_secs(30)));
    let fake = Fake::start(answers.routes()).await;
    let app = app_keeping(&fake.url(), quiet());
    let started = Instant::now();
    let board: Board = read(&app, API).await;
    let took = started.elapsed();
    all_failed(&board, &Text::new("upstream-slow"));
    assert!(took >= Duration::from_secs(4), "{took:?}");
    assert!(took < resource_scheduler_view::REQUEST_TIMEOUT, "{took:?}");
}

#[tokio::test]
async fn 要る欄の無い答えは_読めない答えとする() {
    let now = at("10:00:00");
    let cases = [
        // Key が無い。
        (
            "/permits",
            json!({"now": now, "permits": [{"id": 1, "from": at("10:00:00"), "until": at("10:10:00")}]}),
        ),
        // 始まりが無い（生成した client は 1970-01-01 で埋める）。
        (
            "/permits",
            json!({"now": now, "permits": [{"id": 1, "key": "member-a", "until": at("10:10:00")}]}),
        ),
        // 回数が負。
        (
            "/permits",
            json!({"now": now, "permits": [{"id": 1, "key": "member-a", "from": at("10:00:00"), "until": at("10:10:00"), "runs": -1}]}),
        ),
        // 回の id が無い。
        (
            "/runs",
            json!({"now": now, "runs": [{"key": "member-a", "at": at("10:00:00")}]}),
        ),
        // 頼んだ時刻が無い。
        (
            "/asks",
            json!({"now": now, "asks": [{"id": "ask-1", "key": "member-a", "seenAt": at("10:00:00")}]}),
        ),
        // 知らせの時刻が無い。
        (
            "/notices",
            json!({"now": now, "notices": [{"id": 1, "kind": "runUnknown"}]}),
        ),
        // 輪の本数が 0（欠けた欄は 0 で埋まる）。
        (
            "/lines",
            json!({"lines": {"maxMinutes": 60, "loadLimit": 50}}),
        ),
        // 今の時刻が無い。
        ("/state", json!({"usable": true})),
        // JSON でない。
        ("/scope", json!("字")),
    ];
    for (path, body) in cases {
        let answers = Answers::full();
        answers.set(path, Reply::Json(body.clone()));
        let fake = Fake::start(answers.routes()).await;
        let app = app_keeping(&fake.url(), quiet());
        let board: Board = read(&app, API).await;
        let why = Text::new("upstream-unreadable");
        let failed = match path {
            "/permits" => board.permits.failed(),
            "/runs" => board.runs.failed(),
            "/asks" => board.asks.failed(),
            "/notices" => board.notices.failed(),
            "/lines" => board.lines.failed(),
            "/state" => board.state.failed(),
            "/scope" => board.auto.failed(),
            _ => unreachable!(),
        };
        assert_eq!(failed, Some(&why), "{path}: {body}");
    }
}

#[tokio::test]
async fn 知らない字は_落とさずに運ぶ() {
    let answers = Answers::full();
    let mut odd = permit(9, "member-a");
    odd["kinds"] = json!(["cargo", "new-kind"]);
    answers.set(
        "/permits",
        Reply::Json(json!({"now": at("10:00:00"), "permits": [odd]})),
    );
    let fake = Fake::start(answers.routes()).await;
    let app = app_keeping(&fake.url(), quiet());
    let board: Board = read(&app, API).await;
    assert_eq!(
        board.permits.ready().unwrap()[0].kinds,
        ["cargo", "new-kind"]
    );
}

#[tokio::test]
async fn 今の状態は_画面が開いていなくても読み続け_load_の点を貯める() {
    let answers = Answers::full();
    let fake = Fake::start(answers.routes()).await;
    let keep = Keep {
        state: Duration::from_millis(40),
        ..Keep::default()
    };
    let app = app_keeping(&fake.url(), keep);
    // 画面は読まない。見回りだけが、今の状態を読む。
    tokio::time::sleep(Duration::from_millis(250)).await;
    let seen = fake.seen();
    let states = count(&seen, "/state");
    assert!(states >= 3, "{states}");
    assert_eq!(seen.len(), states, "今の状態のほかは読まない");
    // load の無い答え（計測に聞けない時）は、点を足さない。
    let mut blind = state(0.0);
    blind.as_object_mut().unwrap().remove("load1");
    blind["usable"] = json!(false);
    blind["metricsError"] = json!("unreachable");
    answers.set("/state", Reply::Json(blind));
    tokio::time::sleep(Duration::from_millis(100)).await;
    let board: Board = read(&app, API).await;
    let points = board.load.len();
    assert!(points >= 3, "{points}");
    assert!(board.load.windows(2).all(|w| w[0].at < w[1].at));
    assert!(board.load.iter().all(|p| p.load1 == 3.5));
    let state = board.state.ready().unwrap();
    assert_eq!(state.load1, None);
    assert_eq!(state.metrics_error.as_deref(), Some("unreachable"));
    tokio::time::sleep(Duration::from_millis(100)).await;
    let later: Board = read(&app, API).await;
    assert_eq!(later.load.len(), points);
    // Router を捨てれば、見回りも終わる。
    drop(app);
    tokio::time::sleep(Duration::from_millis(100)).await;
    let before = count(&fake.seen(), "/state");
    tokio::time::sleep(Duration::from_millis(150)).await;
    assert_eq!(count(&fake.seen(), "/state"), before);
}

#[tokio::test]
async fn 書く_method_は断り_head_は受ける() {
    let app = app_on(NOWHERE);
    for method in ["POST", "PUT", "DELETE", "PATCH"] {
        let request = Request::builder()
            .method(method)
            .uri(API)
            .header("host", "127.0.0.1:8825")
            .body(Body::empty())
            .unwrap();
        let (status, _, _) = send(&app, request).await;
        assert_eq!(status, StatusCode::METHOD_NOT_ALLOWED, "{method}");
    }
    let head = Request::builder()
        .method("HEAD")
        .uri(API)
        .header("host", "127.0.0.1:8825")
        .body(Body::empty())
        .unwrap();
    let (status, _, body) = send(&app, head).await;
    assert_eq!(status, StatusCode::OK);
    assert!(body.is_empty());
}
