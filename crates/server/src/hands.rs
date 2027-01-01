//! 手の卓: resource-scheduler へ書く 3 つの操作の中継（path と本文の形は [`resource_scheduler_view_core::hands`]）。
//!
//! - 在るのは、設定 `RESOURCE_SCHEDULER_VIEW_HANDS=on` で起こした時だけ（[`crate::Config::hands`]）。切なら、道そのものを置かない。
//! - 中継するのは、自動の入り切り（`SetAuto`）・自動の範囲（`PutScope`）・知らせの受け取り（`TakeNotice`）の 3 つだけ。
//!   割り当てを置く・消す、線の値、手の道の切り替え、記録の入れは、中継の code を持たない。
//! - 要求がここへ届くのは、アクセス制御の層（`guard.rs`）が、`Host`・`Origin`・画面の header・本文の型を全て見た後。
//! - 押した者の名と訳が無ければ断る。名は resource-scheduler の記録に `view:<名>` で残し、訳はここの記録（stdout）に残す
//!   （呼ぶ前に `hands pressed` の行、返った後に結果の `hands` の行）。
//!   名は自分で書く字で、誰が押したかを確かめる仕組みではない。
//! - 数の形を見て、値が線に合うかは resource-scheduler に任せる。resource-scheduler が断った訳は、そのまま返す。
use std::sync::Arc;

use axum::Json;
use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use resource_scheduler_view_core::hands::{Done, PutScope, Refused, SetAuto, Signed};
use resource_scheduler_view_core::text::Text;

use crate::board::Reader;

/// 断る答え（訳を `{"reason": …}` で返す）。
fn refuse(status: StatusCode, reason: Text) -> Response {
    (status, Json(Refused { reason })).into_response()
}

/// 本文を読めなかった時の答え。
/// 記録には、決まった字と状態だけを出す（本文から引いた字を写さない。欄の名などに改行を入れて、偽の行を足せるため）。
fn unreadable(rejection: &JsonRejection) -> Response {
    tracing::info!(
        status = rejection.status().as_u16(),
        "hands: 本文を読めない"
    );
    refuse(StatusCode::BAD_REQUEST, Text::new("hands-body"))
}

/// 押した跡を、resource-scheduler を呼ぶ前に記録に 1 行残す（操作・名・訳・中身）。
/// 呼んだ後に答えを待つ側が落とされても（時間切れ・ブラウザが閉じた）、誰がなぜ押したかは残る。
fn pressed(operation: &str, signed: &Signed, detail: &str) {
    tracing::info!(
        operation,
        by = signed.by,
        why = signed.why,
        detail,
        "hands pressed"
    );
}

/// 結果を記録に 1 行残す（操作・名・結果）。
fn record(operation: &str, signed: &Signed, outcome: &Result<Done, (StatusCode, Text)>) {
    let result = match outcome {
        Ok(_) => "ok".to_owned(),
        Err((status, _)) => format!("refused {}", status.as_u16()),
    };
    tracing::info!(operation, by = signed.by, result, "hands");
}

/// 結果を答えにする（通ったら、控えを捨てて、次の `/api/board` に新しい値を出す）。
fn finish(reader: &Reader, outcome: Result<Done, (StatusCode, Text)>) -> Response {
    match outcome {
        Ok(done) => {
            reader.forget();
            Json(done).into_response()
        }
        Err((status, reason)) => refuse(status, reason),
    }
}

/// `PUT /api/hands/auto`: 自動を止める・戻す。
pub async fn auto(
    State(reader): State<Arc<Reader>>,
    body: Result<Json<SetAuto>, JsonRejection>,
) -> Response {
    let Json(body) = match body {
        Ok(body) => body,
        Err(e) => return unreadable(&e),
    };
    let signed = match body.signed.check() {
        Ok(signed) => signed,
        Err(reason) => return refuse(StatusCode::BAD_REQUEST, reason),
    };
    pressed("SetAuto", &signed, if body.on { "on" } else { "off" });
    let outcome = reader
        .upstream()
        .set_auto(body.on, &signed.upstream_name())
        .await
        .map(|()| Done { taken: None });
    record("SetAuto", &signed, &outcome);
    finish(&reader, outcome)
}

/// `PUT /api/hands/scope`: 自動の範囲を置く。
pub async fn scope(
    State(reader): State<Arc<Reader>>,
    body: Result<Json<PutScope>, JsonRejection>,
) -> Response {
    let Json(body) = match body {
        Ok(body) => body,
        Err(e) => return unreadable(&e),
    };
    let signed = match body.signed.check() {
        Ok(signed) => signed,
        Err(reason) => return refuse(StatusCode::BAD_REQUEST, reason),
    };
    if let Err(reason) = body.scope.check() {
        return refuse(StatusCode::BAD_REQUEST, reason);
    }
    let detail = serde_json::to_string(&body.scope).unwrap_or_default();
    pressed("PutScope", &signed, &detail);
    let outcome = reader
        .upstream()
        .put_scope(&body.scope, &signed.upstream_name())
        .await
        .map(|()| Done { taken: None });
    record("PutScope", &signed, &outcome);
    finish(&reader, outcome)
}

/// `POST /api/hands/notices/<番号>/take`: 知らせを受け取った事にする。
pub async fn take(
    State(reader): State<Arc<Reader>>,
    Path(id): Path<i64>,
    body: Result<Json<Signed>, JsonRejection>,
) -> Response {
    let Json(body) = match body {
        Ok(body) => body,
        Err(e) => return unreadable(&e),
    };
    let signed = match body.check() {
        Ok(signed) => signed,
        Err(reason) => return refuse(StatusCode::BAD_REQUEST, reason),
    };
    pressed("TakeNotice", &signed, &id.to_string());
    let outcome = reader
        .upstream()
        .take_notice(id, &signed.upstream_name())
        .await
        .map(|taken| Done { taken: Some(taken) });
    record("TakeNotice", &signed, &outcome);
    finish(&reader, outcome)
}
