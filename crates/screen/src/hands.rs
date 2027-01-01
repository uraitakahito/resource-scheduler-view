//! 手の卓（書く 3 つの操作）の、画面の側の組み立て: 書いた欄から要求を作り、答えを字にする。
//! ブラウザには触れない（native で試験できる）。押す物と欄は `page.rs`、送るのは `web.rs`。
//!
//! 卓が出るのは、server が手の卓を入れて起きている時（`/api/board` の `hands` が真）だけ。
use resource_scheduler_view_core::board::Auto;
use resource_scheduler_view_core::hands::{
    self, Done, NUMBER_MAX, PutScope, Refused, Scope, SetAuto, Signed,
};
use resource_scheduler_view_core::text::Text;

use crate::words::{Lang, t, t_with, text};

/// 範囲の数の欄（欄の id の尾と、字の鍵）。[`Form::numbers`] の並び。
pub const NUMBERS: [(&str, &str); 6] = [
    ("minutes", "auto-minutes"),
    ("runs", "auto-runs"),
    ("per30", "auto-per30"),
    ("load", "auto-load"),
    ("poll", "auto-poll"),
    ("keeper", "auto-keeper"),
];

/// 卓に書いた欄（字のまま）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Form {
    pub by: String,
    pub why: String,
    /// 種（`,`・`、`・`・`・空白で区切る）。
    pub kinds: String,
    /// 数の欄（[`NUMBERS`] の並び）。
    pub numbers: [String; 6],
}

/// 送る要求。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Call {
    pub method: &'static str,
    pub path: String,
    /// 本文（JSON）。
    pub body: String,
}

impl Form {
    /// 今の範囲を、欄の字にする（卓を初めて出す時に入れる）。
    pub fn filled(auto: &Auto) -> Self {
        Self {
            kinds: auto.kinds.join(", "),
            numbers: [
                auto.max_minutes,
                auto.max_runs,
                auto.max_per30,
                auto.load_below,
                auto.poll_seconds,
                auto.keeper_wait_minutes,
            ]
            .map(|n| n.to_string()),
            ..Self::default()
        }
    }

    fn signed(&self) -> Result<Signed, Text> {
        Signed {
            by: self.by.clone(),
            why: self.why.clone(),
        }
        .check()
    }

    /// 自動を止める（`on` が偽）・戻す（真）要求。名と訳が無ければ、その訳。
    pub fn auto(&self, on: bool) -> Result<Call, Text> {
        let body = SetAuto {
            on,
            signed: self.signed()?,
        };
        Ok(call(
            "PUT",
            hands::AUTO.to_owned(),
            serde_json::to_string(&body),
        ))
    }

    /// 自動の範囲を置く要求。数でない欄・形の違う種は、その訳。
    pub fn scope(&self) -> Result<Call, Text> {
        let signed = self.signed()?;
        let number = |s: &String| {
            let s = s.trim();
            let digits = !s.is_empty() && s.len() <= 9 && s.bytes().all(|b| b.is_ascii_digit());
            digits
                .then(|| s.parse::<u32>().ok())
                .flatten()
                .ok_or_else(|| Text::new("hands-scope-number").with("n", i64::from(NUMBER_MAX)))
        };
        let [minutes, runs, per30, load, poll, keeper] = &self.numbers;
        let scope = Scope {
            kinds: self
                .kinds
                .split(|c: char| c == ',' || c == '、' || c == '・' || c.is_whitespace())
                .filter(|k| !k.is_empty())
                .map(str::to_owned)
                .collect(),
            max_minutes: number(minutes)?,
            max_runs: number(runs)?,
            max_per30: number(per30)?,
            load_below: number(load)?,
            poll_seconds: number(poll)?,
            keeper_wait_minutes: number(keeper)?,
        };
        scope.check()?;
        Ok(call(
            "PUT",
            hands::SCOPE.to_owned(),
            serde_json::to_string(&PutScope { scope, signed }),
        ))
    }

    /// 知らせ `id` を受け取った事にする要求。
    pub fn take(&self, id: i64) -> Result<Call, Text> {
        Ok(call(
            "POST",
            hands::take(id),
            serde_json::to_string(&self.signed()?),
        ))
    }
}

/// 本文（JSON にした字。JSON にできなければ空で、server が断る）を持つ要求。
fn call(method: &'static str, path: String, body: serde_json::Result<String>) -> Call {
    Call {
        method,
        path,
        body: body.unwrap_or_default(),
    }
}

/// 送る前に断った訳の字。
pub fn unsent(lang: Lang, why: &Text) -> String {
    text(lang, why)
}

/// 答え（状態と本文）を、卓に出す字にする。通ったかと、字。
pub fn outcome(lang: Lang, status: u16, body: &[u8]) -> (bool, String) {
    if (200..300).contains(&status) {
        let taken = serde_json::from_slice::<Done>(body)
            .ok()
            .and_then(|d| d.taken);
        let key = if taken == Some(false) {
            "hands-not-taken"
        } else {
            "hands-done"
        };
        return (true, t(lang, key).to_owned());
    }
    // 手の卓の断り（形の違い・resource-scheduler の断り）は訳を持つ。守りの層の断りなどは、状態だけを出す。
    let why = serde_json::from_slice::<Refused>(body).map_or_else(
        |_| t_with(lang, "hands-status", &[("status", &status.to_string())]),
        |refused| text(lang, &refused.reason),
    );
    (false, t_with(lang, "hands-refused", &[("why", &why)]))
}

/// 答えが無かった時（server が答えない・時間切れ）の字。
pub fn unanswered(lang: Lang) -> String {
    t_with(
        lang,
        "hands-refused",
        &[("why", t(lang, "failure-unreachable"))],
    )
}

#[cfg(test)]
mod tests {
    // 試験の名は日本語で書く。
    #![allow(non_snake_case)]
    use serde_json::{Value, json};

    use super::*;
    use crate::state::tests::board;

    fn form() -> Form {
        let board = board();
        Form {
            by: " member-a ".to_owned(),
            why: "作り物の訳".to_owned(),
            ..Form::filled(board.auto.ready().unwrap())
        }
    }

    fn body(call: &Call) -> Value {
        serde_json::from_str(&call.body).unwrap()
    }

    #[test]
    fn 今の範囲を欄に入れ_そのまま置く要求になる() {
        let form = form();
        let auto = board().auto.ready().unwrap().clone();
        assert_eq!(form.kinds, auto.kinds.join(", "));
        assert_eq!(form.numbers[0], auto.max_minutes.to_string());
        assert_eq!(form.numbers[5], auto.keeper_wait_minutes.to_string());
        let call = form.scope().unwrap();
        assert_eq!(
            (call.method, call.path.as_str()),
            ("PUT", "/api/hands/scope")
        );
        let sent = body(&call);
        assert_eq!(sent["by"], "member-a");
        assert_eq!(sent["why"], "作り物の訳");
        assert_eq!(sent["scope"]["kinds"], json!(auto.kinds));
        assert_eq!(sent["scope"]["maxPer30"], auto.max_per30);
        assert_eq!(sent["scope"]["loadBelow"], auto.load_below);
    }

    #[test]
    fn 自動の入り切りと知らせの受け取りの要求() {
        let call = form().auto(false).unwrap();
        assert_eq!(
            (call.method, call.path.as_str()),
            ("PUT", "/api/hands/auto")
        );
        assert_eq!(
            body(&call),
            json!({ "on": false, "by": "member-a", "why": "作り物の訳" })
        );
        assert_eq!(body(&form().auto(true).unwrap())["on"], true);
        let call = form().take(7).unwrap();
        assert_eq!(
            (call.method, call.path.as_str()),
            ("POST", "/api/hands/notices/7/take")
        );
        assert_eq!(
            body(&call),
            json!({ "by": "member-a", "why": "作り物の訳" })
        );
    }

    #[test]
    fn 名か訳が無ければ_どの要求も作らない() {
        let mut nameless = form();
        nameless.by = "  ".to_owned();
        let name = Text::new("hands-name").with("n", 40);
        assert_eq!(nameless.auto(true), Err(name.clone()));
        assert_eq!(nameless.scope(), Err(name.clone()));
        assert_eq!(nameless.take(1), Err(name.clone()));
        assert_eq!(unsent(Lang::Ja, &name), "名を書く（40 字まで）");
        let mut silent = form();
        silent.why = String::new();
        let why = Text::new("hands-why").with("n", 200);
        assert_eq!(silent.auto(true), Err(why.clone()));
        assert_eq!(
            unsent(Lang::En, &why),
            "Write a reason (up to 200 characters)"
        );
    }

    #[test]
    fn 範囲の欄は_数と種の形を見る() {
        let number = Text::new("hands-scope-number").with("n", 100_000);
        for bad in ["", "abc", "-1", "1.5", "0", "100001", "9999999999"] {
            let mut form = form();
            form.numbers[2] = bad.to_owned();
            assert_eq!(form.scope(), Err(number.clone()), "{bad}");
        }
        let mut form = form();
        form.kinds = "cargo、 vitest・playwright".to_owned();
        assert_eq!(
            body(&form.scope().unwrap())["scope"]["kinds"],
            json!(["cargo", "vitest", "playwright"])
        );
        form.kinds = " , ".to_owned();
        assert_eq!(form.scope(), Err(Text::new("hands-scope-kinds")));
        assert_eq!(
            unsent(Lang::Ja, &number),
            "範囲の数は、1 から 100000 までの整数で書く"
        );
    }

    #[test]
    fn 答えを字にする() {
        assert_eq!(
            outcome(Lang::Ja, 200, b"{}"),
            (true, "送りました".to_owned())
        );
        assert_eq!(
            outcome(Lang::Ja, 200, br#"{"taken":true}"#),
            (true, "送りました".to_owned())
        );
        assert_eq!(
            outcome(Lang::Ja, 200, br#"{"taken":false}"#),
            (true, "もう受け取ってあるか、無い知らせでした".to_owned())
        );
        // resource-scheduler の断りは、その字のまま。
        assert_eq!(
            outcome(Lang::Ja, 409, r#"{"reason":"作り物の断り"}"#.as_bytes()),
            (false, "断られました（作り物の断り）".to_owned())
        );
        assert_eq!(
            outcome(
                Lang::En,
                502,
                br#"{"reason":{"key":"upstream-unreachable"}}"#
            )
            .1,
            format!("Refused ({})", t(Lang::En, "upstream-unreachable"))
        );
        // 守りの層の断りは、状態だけ。
        assert_eq!(
            outcome(
                Lang::Ja,
                403,
                br#"{"message":"x","code":"errors.hands","values":{}}"#
            ),
            (false, "断られました（状態 403）".to_owned())
        );
        assert_eq!(
            unanswered(Lang::Ja),
            "断られました（画面のサーバーが答えない）"
        );
    }
}
