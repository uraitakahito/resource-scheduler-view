//! resource-scheduler-view の server: CPU の割り当てのスケジューラー（resource-scheduler）の今の様子を見せる画面を配る所。
//!
//! 今あるのは骨だけ: 設定（[`config`]）・アクセス制御の層（`guard.rs`。断る答えの形は `errors.rs`）・`/healthz`・
//! 代わりの画面を配るパス（`/` と、その style・tab の印。`web.rs`）。
//! data は持たない。鍵も token も持たない。
pub mod config;
mod errors;
mod guard;
mod web;

use std::time::Duration;

use axum::Router;
use axum::http::{HeaderMap, header};
use axum::middleware;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use tower_http::compression::CompressionLayer;

/// 画面の応答に付ける Content-Security-Policy。style と画像は、resource-scheduler-view 自身が配る file だけを許す。
/// 今の代わりの画面は script を持たず、どこにも聞かないので、script と通信は許さない。
pub const CSP: &str = "default-src 'none'; style-src 'self'; img-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'";

/// 1 つの問い合わせにかけてよい長さ。過ぎれば 503 `Unavailable` で返す。
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(5);

/// 本文の上限（axum の既定と同じ 2 MiB）。超えれば 413 `PayloadTooLarge` で返す。
pub const BODY_LIMIT: usize = 2 * 1024 * 1024;

/// アクセス制御の層の設定（既定は、それぞれの定数。試験は短くする）。
#[derive(Clone, Debug)]
pub struct Config {
    /// 1 つの問い合わせにかけてよい長さ（既定は [`REQUEST_TIMEOUT`]）。
    pub timeout: Duration,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            timeout: REQUEST_TIMEOUT,
        }
    }
}

/// 動かす Router。
pub fn app() -> Router {
    app_with(Config::default())
}

/// 動かす Router（設定を渡す）。
pub fn app_with(config: Config) -> Router {
    let mut router = Router::new().route("/healthz", get(healthz));
    for (n, asset) in web::ASSETS.iter().enumerate() {
        router = router.route(
            asset.path,
            get(move |headers: HeaderMap| web::serve(n, headers)),
        );
    }
    router
        // 一番内に置く: パスの答え（画面の file・`/healthz` の JSON など）だけを、`Accept-Encoding: gzip` の問いに gzip で返す。
        // アクセス制御の層が断る答えは縮めない。`HEAD` の本文を捨てる層（guard）より内なので、`HEAD` の header は `GET` と同じ。
        .layer(CompressionLayer::new())
        .layer(middleware::from_fn(guard::limit))
        .layer(middleware::from_fn_with_state(
            config.timeout,
            guard::timeout,
        ))
        .layer(middleware::from_fn(guard::guard))
        // 一番外に置く。guard が断った答えにも付く。
        .layer(middleware::from_fn(guard::stamp))
}

/// `GET /healthz`: resource-scheduler-view 自身が生きているか。resource-scheduler には依らない。
async fn healthz() -> Response {
    let now = time::OffsetDateTime::now_utc()
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap_or_default();
    let body = serde_json::json!({
        "status": "ok",
        "version": env!("CARGO_PKG_VERSION"),
        "now": now,
    });
    (
        [(header::CONTENT_TYPE, "application/json")],
        body.to_string(),
    )
        .into_response()
}
