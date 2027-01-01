//! resource-scheduler-view の server: CPU の割り当てのスケジューラー（resource-scheduler）の今の様子を見せる画面を配る所。
//!
//! 今あるのは: 設定（[`config`]）・アクセス制御の層（`guard.rs`。断る答えの形は `errors.rs`）・`/healthz`・
//! 手の卓（`hands.rs`。入れて起こした時だけ在る、resource-scheduler へ書く 3 つの操作の中継）・
//! 画面を配るパス（`/` と見方の `/lanes`・`/road`、その style・script・wasm・tab の印。`web.rs`）・画面と一緒に配る物の許しの文
//! （`/licenses/<名>`。`licenses.rs`）・画面が読むパス（`/api/board`。[`board`]。resource-scheduler の今の様子を読んで控え、画面の形にして返す。呼ぶ所は `upstream.rs`）。
//! disk には何も書かない（読んだ答えと load の直近 60 分を、memory に控えるだけ）。鍵も token も持たない。
//! resource-scheduler へ書くのは、手の卓を入れて起こした時の 3 つの操作だけ（既定は切で、読むだけ）。
pub mod board;
pub mod config;
mod errors;
mod guard;
mod hands;
mod licenses;
mod upstream;
mod web;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::extract::Path;
use axum::http::{HeaderMap, header};
use axum::middleware;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use tower_http::compression::CompressionLayer;

pub use crate::licenses::{DEFAULT_DIR as DEFAULT_LICENSES_DIR, HTML_CSP as LICENSES_HTML_CSP};

/// 画面の応答に付ける Content-Security-Policy。script・style・画像・通信は、resource-scheduler-view 自身が配る物だけを許す。
/// 画面は WebAssembly で配るので、`'wasm-unsafe-eval'` で wasm を組んで動かすことだけを許す。
/// JavaScript の `eval`（`'unsafe-eval'`）と、inline の script・`<style>`・要素の `style` 属性は許さない
/// （画面は、位置と色を CSSOM で書く）。
pub const CSP: &str = "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; img-src 'self'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'";

/// 1 つの問い合わせにかけてよい長さ。過ぎれば 503 `Unavailable` で返す（呼ぶ先を待つのは、`upstream::TIMEOUT` の 4 秒まで）。
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(5);

/// 本文の上限（axum の既定と同じ 2 MiB）。超えれば 413 `PayloadTooLarge` で返す。
pub const BODY_LIMIT: usize = 2 * 1024 * 1024;

/// アクセス制御の層・許しの文のパス・画面が読むパスの設定（既定は、それぞれの定数。試験は短くする・folder や聞く先を替える）。
#[derive(Clone, Debug)]
pub struct Config {
    /// 1 つの問い合わせにかけてよい長さ（既定は [`REQUEST_TIMEOUT`]）。
    pub timeout: Duration,
    /// `/licenses/<名>` が読む folder（既定は [`DEFAULT_LICENSES_DIR`]。image の `/licenses`）。
    pub licenses_dir: PathBuf,
    /// resource-scheduler の API の聞く先（`http://<host>:<port>`。既定は [`config::DEFAULT_UPSTREAM_URL`]）。
    pub upstream: String,
    /// 読んだ答えを控える長さ（既定は [`board::Keep`] の既定）。
    pub keep: board::Keep,
    /// 手の卓（resource-scheduler へ書く 3 つの操作の中継）を入れるか（既定は切。切なら、書く道そのものを置かない）。
    pub hands: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            timeout: REQUEST_TIMEOUT,
            licenses_dir: PathBuf::from(DEFAULT_LICENSES_DIR),
            upstream: config::DEFAULT_UPSTREAM_URL.to_owned(),
            keep: board::Keep::default(),
            hands: false,
        }
    }
}

impl Config {
    /// 読んだ設定（環境変数）の聞く先を使う設定。ほかは既定。
    pub fn from_settings(settings: &config::Settings) -> Self {
        Self {
            upstream: settings.upstream.url(),
            hands: settings.hands,
            ..Self::default()
        }
    }
}

/// 動かす Router。
pub fn app() -> Router {
    app_with(Config::default())
}

/// 動かす Router（設定を渡す）。tokio の runtime の中で呼ぶ（今の状態を読み続ける見回りを起こす）。
pub fn app_with(config: Config) -> Router {
    let reader = Arc::new(board::Reader::new(
        &config.upstream,
        config.keep,
        config.hands,
    ));
    board::Reader::watch(&reader);
    let licenses_dir = Arc::new(config.licenses_dir);
    let mut router = Router::new()
        .route("/healthz", get(move || healthz(config.hands)))
        .route(
            licenses::PATH,
            get(move |Path(name): Path<String>| async move {
                licenses::serve(&licenses_dir, &name).await
            }),
        )
        .route(
            resource_scheduler_view_core::board::API,
            get(board::board).with_state(reader.clone()),
        );
    // 手の卓の 3 つの道は、入れて起こした時だけ置く（切なら、code に届く道が無い）。
    if config.hands {
        use resource_scheduler_view_core::hands::{AUTO, NOTICES, SCOPE, TAKE};
        router = router.merge(
            Router::new()
                .route(AUTO, put(hands::auto))
                .route(SCOPE, put(hands::scope))
                .route(&format!("{NOTICES}{{id}}{TAKE}"), post(hands::take))
                .with_state(reader),
        );
    }
    for (n, asset) in web::ASSETS.iter().enumerate() {
        router = router.route(
            asset.path,
            get(move |headers: HeaderMap| web::serve(n, headers)),
        );
    }
    // 見方の path（`/lanes`・`/road`）も、入口の HTML を配る。
    for path in web::VIEWS {
        router = router.route(path, get(|headers: HeaderMap| web::serve(0, headers)));
    }
    router
        // 一番内に置く: パスの答え（画面の file・`/healthz`・`/api/…` の JSON など）だけを、`Accept-Encoding: gzip` の問いに gzip で返す。
        // アクセス制御の層が断る答えは縮めない。`HEAD` の本文を捨てる層（guard）より内なので、`HEAD` の header は `GET` と同じ。
        .layer(CompressionLayer::new())
        .layer(middleware::from_fn(guard::limit))
        .layer(middleware::from_fn_with_state(
            config.timeout,
            guard::timeout,
        ))
        .layer(middleware::from_fn_with_state(config.hands, guard::guard))
        // 一番外に置く。guard が断った答えにも付く。
        .layer(middleware::from_fn(guard::stamp))
}

/// `GET /healthz`: resource-scheduler-view 自身が生きているか。resource-scheduler には依らない。
async fn healthz(hands: bool) -> Response {
    let now = time::OffsetDateTime::now_utc()
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap_or_default();
    let body = serde_json::json!({
        "status": "ok",
        "version": env!("CARGO_PKG_VERSION"),
        "now": now,
        // 埋め込んだ画面が、build した物（built）か、代わりの物（placeholder）か。
        "web": web::KIND,
        // 手の卓（書く操作）を入れて起こしてあるか。
        "hands": if hands { "on" } else { "off" },
    });
    (
        [(header::CONTENT_TYPE, "application/json")],
        body.to_string(),
    )
        .into_response()
}
