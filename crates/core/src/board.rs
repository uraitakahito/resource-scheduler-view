//! `GET /api/board` の答え: resource-scheduler の今の様子を、画面の形にした物。
//!
//! - 時刻は全て UNIX のミリ秒。
//! - 節ごとに、読めた中身か、読めなかった訳を持つ（[`Section`]）。resource-scheduler の一部が読めなくても、読めた節は描ける。
//! - 種・流し方・状態などの決まった字は、resource-scheduler の字のまま運ぶ（`cargo`・`permit`・`waiting` など）。
//!   resource-scheduler が後から足した字も落とさずに運び、画面が知らない字として出す。
//! - 回の folder・命令の全文・process の番号は運ばない（画面に要るのは、命令の形まで）。
use serde::{Deserialize, Serialize};

use crate::section::Section;

/// 画面が読むパス。
pub const API: &str = "/api/board";

/// load を覚えておく長さ（ミリ秒）。直近 60 分。
pub const LOAD_WINDOW_MILLIS: i64 = 60 * 60 * 1000;

/// 過ぎた分（終わった回・空けた割り当て）を読む窓の長さ（ミリ秒）。直近 30 分（時間の帯が今の後ろに見せる長さ）。
pub const PAST_WINDOW_MILLIS: i64 = 30 * 60 * 1000;

/// 過ぎた分の回を探すために、窓より前へさかのぼって読む長さ（ミリ秒）。2 時間。
///
/// resource-scheduler は、始まりが読む窓の中の回だけを返す。窓より前に始まって窓の中で終わった回を落とさないように、
/// 前へ広げて読み、[`Past::trim`] で窓に掛かる物に絞る。2 時間は、回の長さの上限（1 回 60 分）と、終わりの知らせの無い回を
/// 流れていると読む長さ（線の値の既定は 90 分）を覆う。
pub const PAST_LOOKBACK_MILLIS: i64 = 2 * 60 * 60 * 1000;

/// `GET /api/board` の答え。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Board {
    /// 答えを組んだ時刻（resource-scheduler-view の時計）。
    pub as_of: i64,
    /// 今の状態（load・コア・計測の新しさ）。いちばん新しく読んだ物。
    pub state: Section<State>,
    /// 1 分の load の、直近 60 分（古い順）。読めなかった回の点は無い。
    pub load: Vec<LoadPoint>,
    /// 線の値（割り当てと回を判じる数）。
    pub lines: Section<Lines>,
    /// 空けていない割り当て（resource-scheduler の並びのまま。始まりの順）。
    pub permits: Section<Vec<Permit>>,
    /// 流れている回。
    pub runs: Section<Vec<Run>>,
    /// 頼みの列。
    pub asks: Section<Vec<Ask>>,
    /// 知らせ。
    pub notices: Section<Vec<Notice>>,
    /// 自動の割り当ての入り切りと、その範囲。
    pub auto: Section<Auto>,
    /// 過ぎた分（直近 30 分の、空けた割り当てと終わった回）。
    pub past: Section<Past>,
    /// 手の卓（書く操作）を入れて起こしてあるか。偽なら、画面は見るだけ。
    #[serde(default)]
    pub hands: bool,
}

/// 今の状態。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct State {
    /// resource-scheduler が、値の新しさを見た時刻。
    pub at: i64,
    /// 判じに使ってよいか（出どころが全て新しく、値が全て在る）。
    pub usable: bool,
    /// 1 分の load average。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub load1: Option<f64>,
    /// コアの数。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cores: Option<u32>,
    /// 使っているコアの数（1 分の平均）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub used_cores: Option<f64>,
    /// memory pressure の段。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory_pressure: Option<i32>,
    /// 出どころごとの新しさ。
    pub sources: Vec<Source>,
    /// container の名ごとの、使っているコアの数（多い順）。
    pub containers: Vec<NamedCores>,
    /// process の名ごとの、使っているコアの数（多い順）。
    pub processes: Vec<NamedCores>,
    /// 計測に聞けなかった訳の鍵（`unreachable`・`timeout`・`returned`・`unreadable`）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metrics_error: Option<String>,
}

/// 値の出どころ 1 つの新しさ。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Source {
    /// 名（`host`・`container`・`pressure`・`process`）。
    pub name: String,
    /// `fresh`・`stale`・`future`・`missing`。
    pub status: String,
    /// 取れてからの秒（`future` なら、先に進んでいる秒）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seconds: Option<i64>,
}

/// 名と、使っているコアの数。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NamedCores {
    pub name: String,
    pub cores: f64,
}

/// load の点 1 つ。
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadPoint {
    /// 読んだ時刻（resource-scheduler-view の時計）。
    pub at: i64,
    pub load1: f64,
}

/// 線の値。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Lines {
    /// 1 つの割り当ての長さの上限（分）。
    pub max_minutes: u32,
    /// 先の割り当てを置ける長さ（時間）。
    pub max_ahead_hours: u32,
    /// これ以上の load では割り当てない・始めない。
    pub load_limit: u32,
    /// 短い物の長さの上限（秒）。
    pub short_seconds: u32,
    /// 短い物を数える窓（分）。
    pub short_window_minutes: u32,
    /// 窓の内の短い物の数の上限。
    pub short_count: u32,
    /// これ以上の load では短い物を流さない。
    pub short_load: u32,
    /// 手で流す同じ種の本数の上限。
    pub hand_limit: u32,
    /// 終わりの知らせの無い回を、流れていると読む長さの上限（分）。
    pub running_max_minutes: u32,
    /// 重ねてよい軽い割り当ての数。
    pub light_max: u32,
    /// 軽い割り当てを重ねる時の load の線。
    pub light_load: u32,
    /// 重なる軽い割り当ての回を止める load の線。
    pub light_stop_load: u32,
    /// 軽い割り当ての内の回の長さの上限（秒）。
    pub light_run_seconds: u32,
    /// 割り当ての内の回数の上限。
    pub max_runs: u32,
    /// 回数を数える窓（分）。
    pub per30_minutes: u32,
    /// Blender の回の長さの上限（秒）。
    pub blender_run_seconds: u32,
}

/// CPU の割り当て 1 つ。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Permit {
    /// resource-scheduler が付けた番号（過ぎた分の記録には無い）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<i64>,
    /// 割り当てを受けるメンバーの Key。
    pub key: String,
    pub project: String,
    /// 何を流すか。
    pub what: String,
    pub from: i64,
    pub until: i64,
    /// 軽い割り当て。
    pub light: bool,
    /// 素で打つ印。
    pub raw: bool,
    /// push を待たせる印。
    pub holds_pushes: bool,
    /// 種。空なら、種を絞らない。
    pub kinds: Vec<String>,
    /// 割り当ての内の回数の上限。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runs: Option<u32>,
    /// 30 分の内の回数の上限。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub per30: Option<u32>,
    /// いつまでの後も、流れている回が在るので空けない時刻。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub held_until: Option<i64>,
    /// 消した時刻（過ぎた分だけ）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub removed: Option<i64>,
    /// 消した訳の字（過ぎた分だけ）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub removed_how: Option<String>,
}

/// 回（CPU 負荷の高い命令 1 度の流し）。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Run {
    pub id: String,
    pub key: String,
    pub project: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    /// 種の字（`cargo`・`vitest` など）。
    pub kind: String,
    /// 流し方（`permit`・`short`・`raw`・`push`）。
    pub mode: String,
    /// 始めた時刻。
    pub at: i64,
    /// 割り当ての内の回なら、その割り当ての番号。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub permit: Option<i64>,
    /// 割り当ての内の回なら、その割り当ての始まり（Key と始まりで、割り当てを名指せる）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub permit_from: Option<i64>,
    /// 軽い割り当ての内の回。
    pub light: bool,
    /// 命令の形。
    pub shape: String,
    /// 流す前の 1 分の load。
    pub load1: f64,
    /// 組み終えて binary を流しているだけの回。
    pub idle: bool,
    /// 止めきれなかった process が、まだ居る。
    pub stuck: bool,
    /// いちばん新しい心拍。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub beat: Option<i64>,
    /// 心拍が切れて、流れているか分からないと見られた時刻。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unknown: Option<i64>,
    /// 終わった時刻。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended: Option<i64>,
    /// 終わり方の字（`end`・`gone`）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_how: Option<String>,
    /// 長さ（秒）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seconds: Option<f64>,
    /// 終了コード。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<i32>,
    /// 命令が止めた訳。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stopped: Option<String>,
}

/// 頼み 1 つ。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Ask {
    pub id: String,
    pub key: String,
    pub project: String,
    pub what: String,
    /// 頼んだ長さ（分）。
    pub minutes: u32,
    /// 軽い割り当てで流せる形。
    pub light: bool,
    pub kinds: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runs: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub per30: Option<u32>,
    /// 状態（`waiting`・`placed`・`withdrawn`・`expired`）。
    pub state: String,
    /// 環境の受け持ちの判じを待っているか。
    pub keeper: bool,
    /// 自動では今割り当てない訳の字。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hold: Option<String>,
    /// 範囲の外になる訳の字。
    pub outside: Vec<String>,
    /// 最後の判じに使った 1 分の load。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub load1: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub judged_at: Option<i64>,
    pub asked_at: i64,
    /// 最後に聞きに来た時刻。
    pub seen_at: i64,
    /// 置いた割り当ての番号。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub permit_id: Option<i64>,
    /// 自動で置いたか。
    pub auto: bool,
}

/// 知らせ 1 つ（環境の受け持ちに見てほしい出来事）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Notice {
    pub id: i64,
    /// 種類の字（`runOverCap`・`askExpired`・`runUnknown`）。
    pub kind: String,
    /// 控えた時刻。
    pub at: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    /// 関わる回の id。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<String>,
    /// 関わる割り当ての番号。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub permit: Option<i64>,
    /// 関わる頼みの id。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ask: Option<String>,
}

/// 自動の割り当ての入り切りと、その範囲。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Auto {
    /// 効かせているか。
    pub on: bool,
    /// 自動で割り当ててよい種。
    pub kinds: Vec<String>,
    pub max_minutes: u32,
    pub max_runs: u32,
    pub max_per30: u32,
    /// 割り当てる時の load の線（これ以上なら割り当てない）。
    pub load_below: u32,
    /// 頼んだ側が聞き直しに来る間隔の上限（秒）。
    pub poll_seconds: u32,
    /// 環境の受け持ちの判じを待つ頼みを、列に残す長さ（分）。
    pub keeper_wait_minutes: u32,
}

/// 過ぎた分。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Past {
    /// 読んだ窓の始まり。
    pub from: i64,
    /// 読んだ窓の終わり。
    pub until: i64,
    /// 窓に掛かる割り当て（空けた物・消した物を含む）。
    pub permits: Vec<Permit>,
    /// 窓に掛かる回（終わった物を含む。窓より前に始まり、窓の中で終わった回も入る）。
    pub runs: Vec<Run>,
}

impl Permit {
    /// 空く時刻: いつまでと、流れている回が在るので空けない時刻の、遅い方。
    pub fn ends(&self) -> i64 {
        self.held_until
            .map_or(self.until, |held| held.max(self.until))
    }

    /// `now` に始まっているか（まだなら、先の割り当て）。
    pub fn started(&self, now: i64) -> bool {
        self.from <= now
    }
}

impl State {
    /// 1 分の load が、線 `limit` のどこまで来ているか（0 から 1。線を越えれば 1）。load か線が無ければ 0。
    pub fn pressure(&self, limit: u32) -> f32 {
        match self.load1 {
            Some(load) if limit > 0 => (load / f64::from(limit)).clamp(0.0, 1.0) as f32,
            _ => 0.0,
        }
    }
}

impl Past {
    /// 窓（`from` から `until`）に掛かる物だけを残す。
    ///
    /// - 割り当て: 始まりが `until` より前で、空いた時刻（いつまでと、消した時刻の早い方）が `from` 以後の物。
    /// - 回: 始まりが `until` より前で、終わりが `from` 以後か、終わりの無い物（まだ流れているか、終わりの知らせが無い）。
    pub fn trim(&mut self) {
        let (from, until) = (self.from, self.until);
        self.permits.retain(|p| {
            let freed = p.removed.map_or(p.until, |removed| removed.min(p.until));
            p.from < until && freed >= from
        });
        self.runs
            .retain(|r| r.at < until && r.ended.is_none_or(|ended| ended >= from));
    }
}

/// load の点の並び（古い順）に、点を 1 つ足し、`now` から [`LOAD_WINDOW_MILLIS`] より古い点を捨てる。
///
/// 時計が戻った時（`point.at` が最後の点より前）は、その点より後の点を捨ててから足す（並びを古い順に保つ）。
pub fn remember(load: &mut Vec<LoadPoint>, point: LoadPoint, now: i64) {
    while load.last().is_some_and(|last| last.at >= point.at) {
        load.pop();
    }
    load.push(point);
    let oldest = now - LOAD_WINDOW_MILLIS;
    let keep = load.partition_point(|p| p.at < oldest);
    load.drain(..keep);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::Text;

    fn point(at: i64, load1: f64) -> LoadPoint {
        LoadPoint { at, load1 }
    }

    #[test]
    fn load_は古い順に足し_60_分より古い点を捨てる() {
        let mut load = Vec::new();
        remember(&mut load, point(0, 1.0), 0);
        remember(&mut load, point(15_000, 2.0), 15_000);
        assert_eq!(load, [point(0, 1.0), point(15_000, 2.0)]);
        // ちょうど 60 分前の点は残り、それより古い点は消える。
        let now = LOAD_WINDOW_MILLIS + 15_000;
        remember(&mut load, point(now, 3.0), now);
        assert_eq!(load, [point(15_000, 2.0), point(now, 3.0)]);
        let later = now + 1;
        remember(&mut load, point(later, 4.0), later);
        assert_eq!(load, [point(now, 3.0), point(later, 4.0)]);
    }

    #[test]
    fn load_は時計が戻れば_後の点を捨てる() {
        let mut load = vec![point(10, 1.0), point(20, 2.0), point(30, 3.0)];
        remember(&mut load, point(20, 9.0), 20);
        assert_eq!(load, [point(10, 1.0), point(20, 9.0)]);
    }

    fn permit(from: i64, until: i64, removed: Option<i64>) -> Permit {
        Permit {
            id: None,
            key: "member-a".into(),
            project: "example".into(),
            what: String::new(),
            from,
            until,
            light: false,
            raw: false,
            holds_pushes: false,
            kinds: vec![],
            runs: None,
            per30: None,
            held_until: None,
            removed,
            removed_how: None,
        }
    }

    fn run(id: &str, at: i64, ended: Option<i64>) -> Run {
        Run {
            id: id.into(),
            key: "member-a".into(),
            project: "example".into(),
            role: None,
            kind: "cargo".into(),
            mode: "short".into(),
            at,
            permit: None,
            permit_from: None,
            light: false,
            shape: String::new(),
            load1: 0.0,
            idle: false,
            stuck: false,
            beat: None,
            unknown: None,
            ended,
            ended_how: None,
            seconds: None,
            status: None,
            stopped: None,
        }
    }

    #[test]
    fn 割り当ての空く時刻と_始まり() {
        let mut p = permit(1000, 2000, None);
        assert_eq!(p.ends(), 2000);
        p.held_until = Some(2500);
        assert_eq!(p.ends(), 2500);
        p.held_until = Some(1500);
        assert_eq!(p.ends(), 2000);
        assert!(!p.started(999));
        assert!(p.started(1000));
    }

    #[test]
    fn load_が線のどこまで来ているか() {
        let mut state = State {
            at: 0,
            usable: true,
            load1: Some(25.0),
            cores: None,
            used_cores: None,
            memory_pressure: None,
            sources: vec![],
            containers: vec![],
            processes: vec![],
            metrics_error: None,
        };
        assert_eq!(state.pressure(50), 0.5);
        assert_eq!(state.pressure(20), 1.0);
        assert_eq!(state.pressure(0), 0.0);
        state.load1 = None;
        assert_eq!(state.pressure(50), 0.0);
    }

    #[test]
    fn 過ぎた分は_窓に掛かる物だけを残す() {
        let mut past = Past {
            from: 1000,
            until: 2000,
            permits: vec![
                // 窓より前に空いた。
                permit(0, 999, None),
                // いつまでは窓の中だが、窓より前に消した。
                permit(0, 1500, Some(900)),
                // 窓の始まりちょうどに空いた。
                permit(0, 1000, None),
                // 窓の中で消した。
                permit(500, 3000, Some(1200)),
                // 窓より後に始まる。
                permit(2000, 3000, None),
            ],
            runs: vec![
                run("ended-before", 100, Some(999)),
                run("ended-inside", 100, Some(1000)),
                run("no-end", 100, None),
                run("inside", 1500, Some(1600)),
                run("after", 2000, None),
            ],
        };
        past.trim();
        let spans: Vec<_> = past.permits.iter().map(|p| (p.from, p.until)).collect();
        assert_eq!(spans, [(0, 1000), (500, 3000)]);
        let ids: Vec<_> = past.runs.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(ids, ["ended-inside", "no-end", "inside"]);
    }

    #[test]
    fn 答えの_json_は_camel_case_で_無い欄は書かない() {
        let permit = Permit {
            id: Some(7),
            key: "example-1".into(),
            project: "example".into(),
            what: "見本の試験".into(),
            from: 1000,
            until: 2000,
            light: true,
            raw: false,
            holds_pushes: false,
            kinds: vec!["cargo".into()],
            runs: Some(3),
            per30: None,
            held_until: None,
            removed: None,
            removed_how: None,
        };
        let json = serde_json::to_value(&permit).unwrap();
        assert_eq!(
            json,
            serde_json::json!({
                "id": 7, "key": "example-1", "project": "example", "what": "見本の試験",
                "from": 1000, "until": 2000, "light": true, "raw": false, "holdsPushes": false,
                "kinds": ["cargo"], "runs": 3,
            })
        );
        assert_eq!(serde_json::from_value::<Permit>(json).unwrap(), permit);
    }

    #[test]
    fn 節は_読めた中身か_訳を持つ() {
        let ready: Section<Vec<Notice>> = Section::Ready(vec![]);
        assert_eq!(
            serde_json::to_value(&ready).unwrap(),
            serde_json::json!({"state": "ready", "data": []})
        );
        let failed: Section<Vec<Notice>> =
            Section::Failed(Text::new("upstream-returned").with("status", 503));
        assert_eq!(
            serde_json::to_value(&failed).unwrap(),
            serde_json::json!({"state": "failed", "data": {"key": "upstream-returned", "values": {"status": 503}}})
        );
    }
}
