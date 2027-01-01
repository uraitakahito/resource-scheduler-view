//! 画面の字（日本語と英語）。小さな表（[`WORDS`]）を鍵で引く。
//!
//! - 言語は、ブラウザの言葉で決める（[`Lang::from_browser`]。`ja` で始まれば日本語、ほかは英語）。
//! - 差し込みは `{ $名 }` と書く（[`t_with`]）。
//! - 引けない鍵は作りの誤り（試験と手元の debug の build で panic）。server が書いた訳（[`Text`]）と、resource-scheduler の
//!   決まった字（種・流し方・状態）の知らない物は、そのまま出す（開いたままの画面が、バージョンの新しい server の字を受けることが在る）。
use resource_scheduler_view_core::text::{Arg, Text};

/// 画面の言語。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lang {
    #[default]
    Ja,
    En,
}

impl Lang {
    /// id（`ja`・`en`。`data-lang` と、HTML の `lang` に書く）。
    pub fn id(self) -> &'static str {
        match self {
            Self::Ja => "ja",
            Self::En => "en",
        }
    }

    /// ブラウザの言葉（`navigator.language`）: `ja` で始まれば日本語、ほかは英語。
    pub fn from_browser(tag: &str) -> Self {
        if tag.to_ascii_lowercase().starts_with("ja") {
            Self::Ja
        } else {
            Self::En
        }
    }
}

/// 鍵・日本語・英語。
pub const WORDS: &[(&str, &str, &str)] = &[
    // 上の帯
    ("version", "バージョン { $version }", "Version { $version }"),
    ("views", "見方", "Views"),
    ("view-ring", "時計の輪", "Clock ring"),
    ("view-lanes", "時間の帯", "Time lanes"),
    ("view-road", "奥行きの道", "Road ahead"),
    ("as-of", "{ $time } に読んだ", "Read at { $time }"),
    // 読み
    ("board-loading", "今の様子を読んでいます…", "Loading…"),
    (
        "board-failed",
        "今の様子を読めません（{ $why }）",
        "Cannot read the current state ({ $why })",
    ),
    (
        "board-stale",
        "読み直せません（{ $why }）。前に読めた物を出しています",
        "Cannot reload ({ $why }). Showing what was read before",
    ),
    (
        "failure-unreachable",
        "画面のサーバーが答えない",
        "the screen's server does not answer",
    ),
    (
        "failure-answered",
        "画面のサーバーが { $status } を返した",
        "the screen's server returned { $status }",
    ),
    (
        "failure-unreadable",
        "答えを読めない",
        "the answer is unreadable",
    ),
    (
        "section-failed",
        "読めません（{ $why }）",
        "Cannot read ({ $why })",
    ),
    // server が答えに書く訳
    (
        "upstream-slow",
        "resource-scheduler の答えが遅い",
        "resource-scheduler is slow to answer",
    ),
    (
        "upstream-unreachable",
        "resource-scheduler につながらない",
        "resource-scheduler is unreachable",
    ),
    (
        "upstream-returned",
        "resource-scheduler が { $status } を返した",
        "resource-scheduler returned { $status }",
    ),
    (
        "upstream-unreadable",
        "resource-scheduler の答えを読めない",
        "the answer from resource-scheduler is unreadable",
    ),
    (
        "lines-not-set",
        "線の値がまだ置かれていない",
        "the lines are not set yet",
    ),
    // 一覧の節
    ("group-now", "今の様子", "Now"),
    ("group-permits", "今の割り当て", "Current permits"),
    ("group-upcoming", "先の割り当て", "Upcoming permits"),
    ("group-runs", "流れている回", "Running"),
    ("group-asks", "頼みの列", "Requests"),
    ("group-notices", "知らせ", "Notices"),
    ("group-auto", "自動の割り当て", "Automatic permits"),
    ("group-lines", "線の値", "Lines"),
    ("none", "ありません", "None"),
    // 今の様子
    ("load", "load（1 分）", "Load (1 min)"),
    (
        "load-of",
        "{ $load }（割り当てない線 { $limit }）",
        "{ $load } (no permits at { $limit })",
    ),
    ("cores", "使っているコア", "Cores in use"),
    (
        "cores-of",
        "{ $used } / { $cores }",
        "{ $used } / { $cores }",
    ),
    ("memory", "memory pressure の段", "Memory pressure level"),
    ("measure", "計測", "Metrics"),
    ("measure-usable", "判じに使える", "usable"),
    (
        "measure-unusable",
        "判じに使えない（古いか、値が欠けている）",
        "not usable (stale or missing)",
    ),
    ("unknown", "分からない", "unknown"),
    // 割り当て・回・頼み・知らせ
    ("span", "{ $from }–{ $until }", "{ $from }–{ $until }"),
    ("who", "{ $key }（{ $project }）", "{ $key } ({ $project })"),
    ("mark-light", "軽い", "light"),
    ("mark-heavy", "重い", "heavy"),
    ("mark-raw", "素で打つ", "raw"),
    ("mark-holds-pushes", "push を待たせる", "holds pushes"),
    (
        "mark-held",
        "回が流れているので { $time } まで空けない",
        "held until { $time } by a running command",
    ),
    ("mark-runs", "{ $runs } 回まで", "up to { $runs } runs"),
    (
        "mark-per30",
        "30 分に { $runs } 回まで",
        "up to { $runs } per 30 min",
    ),
    ("mark-idle", "組み終えて流しているだけ", "built, now idle"),
    (
        "mark-stuck",
        "止めきれない process が居る",
        "a process could not be stopped",
    ),
    (
        "mark-unknown",
        "流れているか分からない",
        "may not be running",
    ),
    (
        "mark-keeper",
        "受け持ちの判じ待ち",
        "waiting for the keeper",
    ),
    ("mark-auto", "自動で置いた", "placed automatically"),
    ("since", "{ $time } から", "since { $time }"),
    ("minutes", "{ $minutes } 分", "{ $minutes } min"),
    ("seconds", "{ $seconds } 秒", "{ $seconds } s"),
    ("hours", "{ $hours } 時間", "{ $hours } h"),
    ("mode-permit", "割り当ての内", "in a permit"),
    ("mode-short", "短い物", "short"),
    ("mode-raw", "素で打った", "raw"),
    ("mode-push", "push の確かめ", "push check"),
    ("ask-waiting", "待っている", "waiting"),
    ("ask-placed", "置かれた", "placed"),
    ("ask-withdrawn", "取り下げた", "withdrawn"),
    ("ask-expired", "期限切れ", "expired"),
    (
        "notice-runOverCap",
        "回が長さの上限を越えた",
        "A run went over its time cap",
    ),
    (
        "notice-askExpired",
        "頼みが期限切れになった",
        "A request expired",
    ),
    (
        "notice-runUnknown",
        "回が流れているか分からない",
        "A run may not be running",
    ),
    // 手の卓
    ("hands-title", "手の卓", "Hands desk"),
    (
        "hands-hint",
        "ここから押した事は、resource-scheduler に書かれます。名と訳を書いてから押します（名は記録に「view:名」で残ります）",
        "What you press here is written to resource-scheduler. Write your name and a reason first (the name is recorded as \"view:name\")",
    ),
    (
        "hands-off",
        "この画面は見るだけです（手の卓は切）",
        "This screen is read-only (the hands desk is off)",
    ),
    ("hands-by", "名", "Name"),
    ("hands-why-label", "訳", "Reason"),
    ("hands-auto-stop", "自動を止める", "Stop auto"),
    ("hands-auto-resume", "自動を戻す", "Resume auto"),
    ("hands-scope", "自動の範囲", "Auto scope"),
    ("hands-scope-put", "範囲を置く", "Put scope"),
    ("hands-take", "受け取る", "Take"),
    ("hands-done", "送りました", "Sent"),
    (
        "hands-not-taken",
        "もう受け取ってあるか、無い知らせでした",
        "Already taken, or no such notice",
    ),
    (
        "hands-refused",
        "断られました（{ $why }）",
        "Refused ({ $why })",
    ),
    ("hands-status", "状態 { $status }", "status { $status }"),
    (
        "hands-name",
        "名を書く（{ $n } 字まで）",
        "Write your name (up to { $n } characters)",
    ),
    (
        "hands-why",
        "訳を書く（{ $n } 字まで）",
        "Write a reason (up to { $n } characters)",
    ),
    (
        "hands-scope-number",
        "範囲の数は、1 から { $n } までの整数で書く",
        "Scope numbers must be integers from 1 to { $n }",
    ),
    (
        "hands-scope-kinds",
        "種は、英小文字・数字・- で 1 つ以上書く",
        "Write at least one kind (lowercase letters, digits and -)",
    ),
    ("hands-body", "本文を読めない", "the body could not be read"),
    // 自動の割り当て
    ("auto-state", "入り切り", "State"),
    ("auto-on", "入", "on"),
    ("auto-off", "切", "off"),
    ("auto-kinds", "割り当ててよい種", "Kinds"),
    ("auto-any", "絞らない", "any"),
    ("auto-minutes", "長さの上限", "Longest"),
    ("auto-runs", "回数の上限", "Most runs"),
    ("auto-per30", "30 分の回数の上限", "Most runs per 30 min"),
    (
        "auto-load",
        "割り当てる load の線",
        "Places permits below load",
    ),
    ("auto-poll", "聞き直しの間隔の上限", "Longest poll interval"),
    (
        "auto-keeper",
        "受け持ちの判じを待つ長さ",
        "Wait for the keeper",
    ),
    // 線の値
    ("line-max-minutes", "割り当ての長さの上限", "Longest permit"),
    (
        "line-max-ahead",
        "先の割り当てを置ける長さ",
        "How far ahead permits go",
    ),
    (
        "line-load-limit",
        "割り当てない・始めない load",
        "No permits or runs at load",
    ),
    (
        "line-short-seconds",
        "短い物の長さの上限",
        "Longest short run",
    ),
    (
        "line-short-count",
        "短い物の数（{ $minutes } 分の内）",
        "Short runs per { $minutes } min",
    ),
    (
        "line-short-load",
        "短い物を流さない load",
        "No short runs at load",
    ),
    (
        "line-hand-limit",
        "手で流す同じ種の本数",
        "Hand runs of one kind at once",
    ),
    (
        "line-running-max",
        "終わりの知らせの無い回を流れていると読む長さ",
        "Assume running without an end for",
    ),
    (
        "line-light-max",
        "重ねてよい軽い割り当て",
        "Light permits that may overlap",
    ),
    (
        "line-light-load",
        "軽い割り当てを重ねる load の線",
        "Overlap light permits below load",
    ),
    (
        "line-light-stop",
        "重なる軽い割り当ての回を止める load",
        "Stop overlapping light runs at load",
    ),
    (
        "line-light-run",
        "軽い割り当ての回の長さの上限",
        "Longest run in a light permit",
    ),
    (
        "line-max-runs",
        "割り当ての内の回数の上限",
        "Most runs in a permit",
    ),
    ("line-per30", "回数を数える窓", "Window for counting runs"),
    (
        "line-blender",
        "Blender の回の長さの上限",
        "Longest Blender run",
    ),
    // 絵
    (
        "canvas-label",
        "CPU の割り当ての今の様子の絵。同じ中身を、横の一覧に字で出している",
        "A picture of the current CPU permits. The list beside it shows the same in text",
    ),
    (
        "canvas-off",
        "このブラウザでは絵を描けません（WebGL2 を使えない）。同じ中身を、一覧に字で出しています",
        "This browser cannot draw the picture (no WebGL2). The list shows the same in text",
    ),
    ("licenses", "許しの文", "Licenses"),
];

fn find(lang: Lang, key: &str) -> Option<&'static str> {
    WORDS
        .iter()
        .find(|(k, _, _)| *k == key)
        .map(|(_, ja, en)| match lang {
            Lang::Ja => *ja,
            Lang::En => *en,
        })
}

/// 鍵 `key` の字。表に無い鍵は作りの誤り（debug の build で panic。release では鍵をそのまま出す）。
pub fn t(lang: Lang, key: &'static str) -> &'static str {
    let found = find(lang, key);
    debug_assert!(found.is_some(), "字の表に無い鍵: {key}");
    found.unwrap_or(key)
}

/// 鍵 `key` の字に、値を差し込む（`{ $名 }` の所）。
pub fn t_with(lang: Lang, key: &'static str, values: &[(&str, &str)]) -> String {
    fill(t(lang, key), values)
}

fn fill(pattern: &str, values: &[(&str, &str)]) -> String {
    values
        .iter()
        .fold(pattern.to_owned(), |text, (name, value)| {
            text.replace(&format!("{{ ${name} }}"), value)
        })
}

/// 決まった字 `value`（resource-scheduler の種・流し方・状態）を、`prefix-value` の鍵で引く。知らない字は、そのまま出す。
pub fn known(lang: Lang, prefix: &str, value: &str) -> String {
    find(lang, &format!("{prefix}-{value}")).map_or_else(|| value.to_owned(), str::to_owned)
}

/// 名の並びを継ぐ（日本語は「・」、英語は「, 」）。
pub fn join(lang: Lang, names: &[String]) -> String {
    names.join(match lang {
        Lang::Ja => "・",
        Lang::En => ", ",
    })
}

/// server が書いた字（訳の鍵と値）を組む。知らない鍵は、鍵と値をそのまま出す。
pub fn text(lang: Lang, text: &Text) -> String {
    let Text::Keyed { key, values } = text else {
        return match text {
            Text::Plain(plain) => plain.clone(),
            Text::Keyed { .. } => String::new(),
        };
    };
    let args: Vec<(String, String)> = values
        .iter()
        .map(|(name, value)| (name.clone(), arg(lang, value)))
        .collect();
    match find(lang, key) {
        Some(pattern) => {
            let pairs: Vec<(&str, &str)> =
                args.iter().map(|(n, v)| (n.as_str(), v.as_str())).collect();
            fill(pattern, &pairs)
        }
        None if args.is_empty() => key.to_string(),
        None => {
            let pairs: Vec<String> = args.iter().map(|(n, v)| format!("{n}={v}")).collect();
            format!("{key}（{}）", pairs.join(", "))
        }
    }
}

fn arg(lang: Lang, value: &Arg) -> String {
    match value {
        Arg::Num(n) => n.to_string(),
        Arg::Str(s) => s.clone(),
        Arg::List { list } => join(lang, list),
        Arg::Text(inner) => text(lang, inner),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 言語は_ブラウザの言葉で決める() {
        for tag in ["ja", "ja-JP", "JA-jp"] {
            assert_eq!(Lang::from_browser(tag), Lang::Ja, "{tag}");
        }
        for tag in ["en-US", "fr", "", "xja"] {
            assert_eq!(Lang::from_browser(tag), Lang::En, "{tag}");
        }
        assert_eq!((Lang::Ja.id(), Lang::En.id()), ("ja", "en"));
    }

    #[test]
    fn 表の鍵は重ならず_どの字も空でなく_差し込む名は日本語と英語で同じ() {
        let names = |s: &str| {
            let mut found: Vec<String> = s
                .split("{ $")
                .skip(1)
                .filter_map(|rest| rest.split_once(" }").map(|(name, _)| name.to_owned()))
                .collect();
            found.sort();
            found.dedup();
            found
        };
        for (n, (key, ja, en)) in WORDS.iter().enumerate() {
            assert!(!ja.is_empty() && !en.is_empty(), "{key}");
            assert!(WORDS[..n].iter().all(|(k, _, _)| k != key), "{key} が 2 度");
            assert_eq!(names(ja), names(en), "{key}");
            // 差し込みの書き方の崩れ（`{$名}` など）が無い。
            assert_eq!(ja.matches('{').count(), ja.matches("{ $").count(), "{key}");
            assert_eq!(en.matches('{').count(), en.matches("{ $").count(), "{key}");
        }
    }

    #[test]
    fn 値を差し込む() {
        assert_eq!(
            t_with(Lang::Ja, "version", &[("version", "0.1.0")]),
            "バージョン 0.1.0"
        );
        assert_eq!(
            t_with(Lang::En, "span", &[("from", "13:05"), ("until", "13:25")]),
            "13:05–13:25"
        );
    }

    #[test]
    fn 決まった字は訳し_知らない字はそのまま出す() {
        assert_eq!(known(Lang::Ja, "mode", "short"), "短い物");
        assert_eq!(known(Lang::En, "ask", "waiting"), "waiting");
        assert_eq!(known(Lang::Ja, "mode", "later-added"), "later-added");
        assert_eq!(
            known(Lang::Ja, "notice", "runOverCap"),
            "回が長さの上限を越えた"
        );
    }

    #[test]
    fn server_の訳を組む() {
        let why = Text::new("upstream-returned").with("status", 503);
        assert_eq!(text(Lang::Ja, &why), "resource-scheduler が 503 を返した");
        assert_eq!(text(Lang::En, &why), "resource-scheduler returned 503");
        assert_eq!(text(Lang::Ja, &Text::plain("そのままの字")), "そのままの字");
        // 知らない鍵は、鍵と値をそのまま。
        assert_eq!(text(Lang::Ja, &Text::new("later-added")), "later-added");
        assert_eq!(
            text(Lang::En, &Text::new("later-added").with("n", 2)),
            "later-added（n=2）"
        );
    }

    #[test]
    fn server_が書く訳の鍵は_全て表に在る() {
        for key in [
            "upstream-slow",
            "upstream-unreachable",
            "upstream-returned",
            "upstream-unreadable",
            "lines-not-set",
        ] {
            assert!(find(Lang::Ja, key).is_some(), "{key}");
        }
    }
}
