//! 手の卓（resource-scheduler へ書く 3 つの操作）の、path と本文の形。server と画面が同じ物を使う。
//!
//! 手の卓は、server を `RESOURCE_SCHEDULER_VIEW_HANDS=on` で起こした時だけ在る（既定は切）。在るのは次の 3 つだけ:
//!
//! | 操作 | method と path | 本文 |
//! |---|---|---|
//! | 自動を止める・戻す | `PUT /api/hands/auto` | [`SetAuto`] |
//! | 自動の範囲を置く | `PUT /api/hands/scope` | [`PutScope`] |
//! | 知らせを受け取った事にする | `POST /api/hands/notices/<番号>/take` | [`Signed`] |
//!
//! どの本文にも、押した者の名（`by`）と訳（`why`）を書く（[`Signed::check`]）。
use serde::{Deserialize, Serialize};

use crate::text::Text;

/// 自動を止める・戻す path。
pub const AUTO: &str = "/api/hands/auto";
/// 自動の範囲を置く path。
pub const SCOPE: &str = "/api/hands/scope";
/// 知らせを受け取る path の頭と尾（間に番号）。
pub const NOTICES: &str = "/api/hands/notices/";
pub const TAKE: &str = "/take";

/// 画面だけが付ける header の名と値（ほかの site の form・画像の要求には付けられない）。
pub const HEADER: &str = "x-resource-scheduler-view";
pub const HEADER_VALUE: &str = "hands";

/// 名の長さの上限（字の数）。
pub const NAME_MAX: usize = 40;
/// 訳の長さの上限（字の数）。
pub const WHY_MAX: usize = 200;
/// 範囲の数の上限（resource-scheduler の型は 32 bit の整数。これより細かい限りは resource-scheduler が判じる）。
pub const NUMBER_MAX: u32 = 100_000;
/// 種の数の上限。
pub const KINDS_MAX: usize = 8;

/// 知らせ `id` を受け取る path。
pub fn take(id: i64) -> String {
    format!("{NOTICES}{id}{TAKE}")
}

/// 知らせを受け取る path なら、その番号。
pub fn taken(path: &str) -> Option<i64> {
    let id = path.strip_prefix(NOTICES)?.strip_suffix(TAKE)?;
    let digits = !id.is_empty() && id.len() <= 18 && id.bytes().all(|b| b.is_ascii_digit());
    if digits { id.parse().ok() } else { None }
}

/// 手の卓の path と method の組か（ほかの書く要求は、手の卓を入れていても受けない）。
pub fn accepts(method: &str, path: &str) -> bool {
    match method {
        "PUT" => path == AUTO || path == SCOPE,
        "POST" => taken(path).is_some(),
        _ => false,
    }
}

/// 記録を字として読む人を欺ける、見えない字か（行と段落の区切り・向きを替える字・幅の無い字）。
/// 名は resource-scheduler の記録に、訳は画面の server の記録に残るので、どちらにも通さない。
fn hidden(c: char) -> bool {
    matches!(
        c,
        '\u{00AD}'
            | '\u{061C}'
            | '\u{180E}'
            | '\u{200B}'..='\u{200F}'
            | '\u{2028}'..='\u{202E}'
            | '\u{2060}'..='\u{206F}'
            | '\u{FEFF}'
            | '\u{FFF9}'..='\u{FFFB}'
    )
}

/// 押した者の名と訳。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Signed {
    /// 押した者の名（自分で書く字。resource-scheduler の記録には `view:<名>` で残る）。
    pub by: String,
    /// 押した訳（画面の server の記録に残る）。
    pub why: String,
}

impl Signed {
    /// 名と訳の形を見る（前後の空白を除いた物を返す）。空・長すぎ・制御の字・見えない字（[`hidden`]）は断る。
    pub fn check(&self) -> Result<Self, Text> {
        let clean = |s: &str, max: usize, key: &'static str| {
            let s = s.trim();
            let ok = !s.is_empty()
                && s.chars().count() <= max
                && !s.chars().any(|c| c.is_control() || hidden(c));
            if ok {
                Ok(s.to_owned())
            } else {
                Err(Text::new(key).with("n", i64::try_from(max).unwrap_or(i64::MAX)))
            }
        };
        Ok(Self {
            by: clean(&self.by, NAME_MAX, "hands-name")?,
            why: clean(&self.why, WHY_MAX, "hands-why")?,
        })
    }

    /// resource-scheduler の記録に残す名。
    pub fn upstream_name(&self) -> String {
        format!("view:{}", self.by)
    }
}

/// 自動を止める・戻す本文。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SetAuto {
    /// 効かせるなら真、止めるなら偽。
    pub on: bool,
    #[serde(flatten)]
    pub signed: Signed,
}

/// 自動の範囲。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Scope {
    pub kinds: Vec<String>,
    pub max_minutes: u32,
    pub max_runs: u32,
    pub max_per30: u32,
    pub load_below: u32,
    pub poll_seconds: u32,
    pub keeper_wait_minutes: u32,
}

impl Scope {
    /// 数と種の形を見る（1 以上 [`NUMBER_MAX`] 以下の数・1 つ以上 [`KINDS_MAX`] 以下の種で、種は英小文字・数字・`-` の 1〜20 字）。
    /// 値が線に合うかは、resource-scheduler が判じる。
    pub fn check(&self) -> Result<(), Text> {
        let numbers = [
            self.max_minutes,
            self.max_runs,
            self.max_per30,
            self.load_below,
            self.poll_seconds,
            self.keeper_wait_minutes,
        ];
        if numbers.iter().any(|n| !(1..=NUMBER_MAX).contains(n)) {
            return Err(Text::new("hands-scope-number").with("n", i64::from(NUMBER_MAX)));
        }
        let kind = |k: &String| {
            (1..=20).contains(&k.len())
                && k.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        };
        if self.kinds.is_empty() || self.kinds.len() > KINDS_MAX || !self.kinds.iter().all(kind) {
            return Err(Text::new("hands-scope-kinds"));
        }
        Ok(())
    }
}

/// 自動の範囲を置く本文。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PutScope {
    pub scope: Scope,
    #[serde(flatten)]
    pub signed: Signed,
}

/// 通った答え。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Done {
    /// 知らせを受け取る操作だけ: この呼びで受け取ったか（もう受け取ってあった・知らない番号なら偽）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub taken: Option<bool>,
}

/// 断った答え（訳）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Refused {
    pub reason: Text,
}

#[cfg(test)]
mod tests {
    // 試験の名は日本語で書く。
    #![allow(non_snake_case)]
    use super::*;

    fn signed(by: &str, why: &str) -> Signed {
        Signed {
            by: by.to_owned(),
            why: why.to_owned(),
        }
    }

    fn scope() -> Scope {
        Scope {
            kinds: vec!["cargo".to_owned(), "vitest".to_owned()],
            max_minutes: 30,
            max_runs: 6,
            max_per30: 6,
            load_below: 20,
            poll_seconds: 60,
            keeper_wait_minutes: 30,
        }
    }

    #[test]
    fn 受ける_path_と_method_は_3_つだけ() {
        assert!(accepts("PUT", AUTO));
        assert!(accepts("PUT", SCOPE));
        assert!(accepts("POST", &take(12)));
        assert_eq!(taken("/api/hands/notices/12/take"), Some(12));
        for (method, path) in [
            ("POST", AUTO),
            ("DELETE", SCOPE),
            ("PUT", "/api/hands/notices/12/take"),
            ("POST", "/api/hands/notices//take"),
            ("POST", "/api/hands/notices/-1/take"),
            ("POST", "/api/hands/notices/1a/take"),
            ("POST", "/api/hands/notices/1/take/"),
            ("POST", "/api/hands/notices/1234567890123456789/take"),
            ("POST", "/api/hands/permits"),
            ("PUT", "/api/board"),
            ("PATCH", AUTO),
        ] {
            assert!(!accepts(method, path), "{method} {path}");
        }
    }

    #[test]
    fn 名と訳は_空と長すぎと制御の字を断り_前後の空白を除く() {
        let ok = signed("  member-a ", " 試しの訳 ").check().unwrap();
        assert_eq!((ok.by.as_str(), ok.why.as_str()), ("member-a", "試しの訳"));
        assert_eq!(ok.upstream_name(), "view:member-a");
        let name = Text::new("hands-name").with("n", 40);
        let why = Text::new("hands-why").with("n", 200);
        assert_eq!(signed("", "x").check(), Err(name.clone()));
        assert_eq!(signed("   ", "x").check(), Err(name.clone()));
        assert_eq!(signed(&"あ".repeat(41), "x").check(), Err(name.clone()));
        assert_eq!(signed("a\nb", "x").check(), Err(name.clone()));
        // 見えない字（行の区切り・向きを替える字・幅の無い字）は、名にも訳にも通さない。
        for hidden in [
            '\u{2028}', '\u{2029}', '\u{202E}', '\u{200B}', '\u{2066}', '\u{FEFF}', '\u{00AD}',
        ] {
            assert_eq!(
                signed(&format!("a{hidden}b"), "x").check(),
                Err(name.clone()),
                "{hidden:?}"
            );
            assert!(
                signed("a", &format!("x{hidden}y")).check().is_err(),
                "{hidden:?}"
            );
        }
        assert!(signed("担当 A-1", "訳（見本）。").check().is_ok());
        assert!(signed(&"あ".repeat(40), "x").check().is_ok());
        assert_eq!(signed("a", "").check(), Err(why.clone()));
        assert_eq!(signed("a", &"x".repeat(201)).check(), Err(why.clone()));
        assert_eq!(signed("a", "x\ty").check(), Err(why));
    }

    #[test]
    fn 範囲は_数と種の形を見る() {
        assert_eq!(scope().check(), Ok(()));
        let number = Text::new("hands-scope-number").with("n", 100_000);
        for change in [
            (|s: &mut Scope| s.max_minutes = 0) as fn(&mut Scope),
            |s| s.load_below = 100_001,
            |s| s.keeper_wait_minutes = 0,
        ] {
            let mut s = scope();
            change(&mut s);
            assert_eq!(s.check(), Err(number.clone()));
        }
        let kinds = Text::new("hands-scope-kinds");
        for bad in [
            vec![],
            vec![String::new()],
            vec!["Cargo".to_owned()],
            vec!["a b".to_owned()],
            vec!["x".repeat(21)],
            vec!["a".to_owned(); 9],
        ] {
            let mut s = scope();
            s.kinds = bad;
            assert_eq!(s.check(), Err(kinds.clone()));
        }
    }

    #[test]
    fn 本文の_JSON_の形() {
        let body: SetAuto =
            serde_json::from_str(r#"{"on":false,"by":"member-a","why":"試し"}"#).unwrap();
        assert!(!body.on);
        assert_eq!(body.signed, signed("member-a", "試し"));
        let body: PutScope = serde_json::from_str(
            r#"{"scope":{"kinds":["cargo"],"maxMinutes":30,"maxRuns":6,"maxPer30":6,"loadBelow":20,"pollSeconds":60,"keeperWaitMinutes":30},"by":"a","why":"b"}"#,
        )
        .unwrap();
        assert_eq!(body.scope.max_per30, 6);
        // 負の数・小数・知らない欄は、読む所で断る。
        assert!(serde_json::from_str::<SetAuto>(r#"{"on":true,"by":"a"}"#).is_err());
        assert!(
            serde_json::from_str::<Scope>(
                r#"{"kinds":[],"maxMinutes":-1,"maxRuns":6,"maxPer30":6,"loadBelow":20,"pollSeconds":60,"keeperWaitMinutes":30}"#
            )
            .is_err()
        );
        assert_eq!(serde_json::to_string(&Done { taken: None }).unwrap(), "{}");
        assert_eq!(
            serde_json::to_string(&Done { taken: Some(true) }).unwrap(),
            r#"{"taken":true}"#
        );
    }
}
