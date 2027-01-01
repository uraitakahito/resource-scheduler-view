//! 画面の状態: 見方・読みの頼みと答え・`document.body` の `data-` の欄に書く字。ブラウザには触れない（native で試験する）。
use resource_scheduler_view_core::board::Board;

use crate::words::{Lang, t, t_with};

/// 読み直す間（ミリ秒）。server の控えの短い方（5 秒）と同じ。
pub const REFRESH_MS: i32 = 5_000;

/// 1 度の読みを待つ上限（ミリ秒）。画面のサーバーは 5 秒で答えを切るので、それより長く取る。
/// 過ぎたら、答えが無い（[`Failure::Unreachable`]）と見る（つながったまま固まったサーバーで、古い物を黙って出し続けない）。
pub const FETCH_TIMEOUT_MS: u32 = 8_000;

/// 見方。path で決まる。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    /// 時計の輪（入口）。
    #[default]
    Ring,
    /// 時間の帯。
    Lanes,
    /// 奥行きの道。
    Road,
}

impl View {
    /// tab に並ぶ順。
    pub const ALL: [Self; 3] = [Self::Ring, Self::Lanes, Self::Road];

    /// id（`data-view` に書く）。
    pub fn id(self) -> &'static str {
        match self {
            Self::Ring => "ring",
            Self::Lanes => "lanes",
            Self::Road => "road",
        }
    }

    pub fn path(self) -> &'static str {
        match self {
            Self::Ring => "/",
            Self::Lanes => "/lanes",
            Self::Road => "/road",
        }
    }

    /// 名の字の鍵。
    pub fn word(self) -> &'static str {
        match self {
            Self::Ring => "view-ring",
            Self::Lanes => "view-lanes",
            Self::Road => "view-road",
        }
    }

    /// path（`location.pathname`）から。知らない path は入口の見方。
    pub fn from_path(path: &str) -> Self {
        let path = path.trim_end_matches('/');
        Self::ALL
            .into_iter()
            .find(|view| view.path().trim_end_matches('/') == path)
            .unwrap_or_default()
    }
}

/// 読めなかった訳（画面のサーバーとの間）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    /// 答えが無い。
    Unreachable,
    /// 200 でない答え。
    Answered(u16),
    /// 答えを読めない。
    Unreadable,
}

impl Failure {
    pub fn words(self, lang: Lang) -> String {
        match self {
            Self::Unreachable => t(lang, "failure-unreachable").to_owned(),
            Self::Answered(status) => {
                t_with(lang, "failure-answered", &[("status", &status.to_string())])
            }
            Self::Unreadable => t(lang, "failure-unreadable").to_owned(),
        }
    }
}

/// `data-` の欄に書く字。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Status {
    pub lang: &'static str,
    pub view: &'static str,
    /// 絵を描けるか（`on`・`off`。WebGL2 を使えなければ `off` で、字の一覧だけを出す）。
    pub canvas: &'static str,
    /// `loading`（まだ読めていない）・`ready`・`stale`（読み直せず、前の物を出している）・`failed`。
    pub board: &'static str,
    /// 今の割り当て・先の割り当て・流れている回・頼み・知らせの数（読めていない節は空）。
    pub permits: String,
    pub upcoming: String,
    pub runs: String,
    pub asks: String,
    pub notices: String,
    /// 1 分の load（小数 1 桁。無ければ空）。
    pub load: String,
}

/// 画面の状態。
#[derive(Debug, Default)]
pub struct Screen {
    pub lang: Lang,
    pub view: View,
    /// 絵を描けない（WebGL2 を使えない）。
    pub no_canvas: bool,
    board: Option<Board>,
    failure: Option<Failure>,
    /// 出した頼みの番号と、使った答えの番号（遅れて届いた古い答えを捨てる）。
    asked: u64,
    used: u64,
}

impl Screen {
    pub fn new(lang: Lang, path: &str) -> Self {
        Self {
            lang,
            view: View::from_path(path),
            ..Self::default()
        }
    }

    /// 読む頼みを 1 つ出す（番号を返す）。
    pub fn fetch(&mut self) -> u64 {
        self.asked += 1;
        self.asked
    }

    /// 頼み `id` の答え。使ったら `true`（もっと新しい頼みの答えを使った後なら、捨てて `false`）。
    pub fn answered(&mut self, id: u64, answer: Result<Vec<u8>, Failure>) -> bool {
        if id <= self.used {
            return false;
        }
        self.used = id;
        match answer.and_then(|body| serde_json::from_slice(&body).map_err(|_| Failure::Unreadable))
        {
            Ok(board) => {
                self.board = Some(board);
                self.failure = None;
            }
            // 前に読めた物は残す。
            Err(failure) => self.failure = Some(failure),
        }
        true
    }

    /// 見方を替える。替わったら、履歴に積む path。
    pub fn go(&mut self, view: View) -> Option<&'static str> {
        (view != self.view).then(|| {
            self.view = view;
            view.path()
        })
    }

    /// 戻る・進むで path が替わった。見方が替わったら `true`。
    pub fn moved(&mut self, path: &str) -> bool {
        let view = View::from_path(path);
        let changed = view != self.view;
        self.view = view;
        changed
    }

    /// いちばん新しく読めた答え。
    pub fn board(&self) -> Option<&Board> {
        self.board.as_ref()
    }

    /// 読みの字（読んでいる・読めない・読み直せない）。読めていれば無い。
    pub fn note(&self) -> Option<String> {
        match (&self.board, self.failure) {
            (None, None) => Some(t(self.lang, "board-loading").to_owned()),
            (None, Some(failure)) => Some(t_with(
                self.lang,
                "board-failed",
                &[("why", &failure.words(self.lang))],
            )),
            (Some(_), Some(failure)) => Some(t_with(
                self.lang,
                "board-stale",
                &[("why", &failure.words(self.lang))],
            )),
            (Some(_), None) => None,
        }
    }

    pub fn status(&self) -> Status {
        let count = |n: Option<usize>| n.map(|n| n.to_string()).unwrap_or_default();
        let board = self.board.as_ref();
        let now = board.map_or(0, |b| b.as_of);
        let permits = board.and_then(|b| b.permits.ready());
        Status {
            lang: self.lang.id(),
            view: self.view.id(),
            canvas: if self.no_canvas { "off" } else { "on" },
            board: match (board, self.failure) {
                (None, None) => "loading",
                (None, Some(_)) => "failed",
                (Some(_), Some(_)) => "stale",
                (Some(_), None) => "ready",
            },
            permits: count(permits.map(|p| p.iter().filter(|p| p.started(now)).count())),
            upcoming: count(permits.map(|p| p.iter().filter(|p| !p.started(now)).count())),
            runs: count(board.and_then(|b| b.runs.ready()).map(Vec::len)),
            asks: count(board.and_then(|b| b.asks.ready()).map(Vec::len)),
            notices: count(board.and_then(|b| b.notices.ready()).map(Vec::len)),
            load: board
                .and_then(|b| b.state.ready())
                .and_then(|s| s.load1)
                .map(crate::list::tenth)
                .unwrap_or_default(),
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use resource_scheduler_view_core::board::{
        Ask, Auto, Lines, LoadPoint, Notice, Past, Permit, Run, State,
    };
    use resource_scheduler_view_core::section::Section;

    use super::*;

    const MINUTE: i64 = 60_000;

    /// 作り物の答え。読んだ時刻は 00:20（UTC）。今の割り当て 1 つ・先の割り当て 1 つ・回・頼み・知らせが 1 つずつ。
    pub(crate) fn board() -> Board {
        let permit = |id, from: i64, until: i64| Permit {
            id: Some(id),
            key: "member-a".into(),
            project: "example".into(),
            what: "試験一式".into(),
            from: from * MINUTE,
            until: until * MINUTE,
            light: false,
            raw: false,
            holds_pushes: false,
            kinds: vec![],
            runs: None,
            per30: None,
            held_until: None,
            removed: None,
            removed_how: None,
        };
        Board {
            as_of: 20 * MINUTE,
            state: Section::Ready(State {
                at: 20 * MINUTE,
                usable: true,
                load1: Some(12.34),
                cores: Some(10),
                used_cores: Some(3.5),
                memory_pressure: Some(1),
                sources: vec![],
                containers: vec![],
                processes: vec![],
                metrics_error: None,
            }),
            load: vec![LoadPoint {
                at: 20 * MINUTE,
                load1: 12.34,
            }],
            lines: Section::Ready(Lines {
                max_minutes: 60,
                max_ahead_hours: 24,
                load_limit: 50,
                short_seconds: 60,
                short_window_minutes: 30,
                short_count: 3,
                short_load: 20,
                hand_limit: 1,
                running_max_minutes: 90,
                light_max: 2,
                light_load: 20,
                light_stop_load: 40,
                light_run_seconds: 300,
                max_runs: 50,
                per30_minutes: 30,
                blender_run_seconds: 600,
            }),
            permits: Section::Ready(vec![
                Permit {
                    light: true,
                    kinds: vec!["cargo".into()],
                    runs: Some(4),
                    per30: Some(4),
                    held_until: Some(35 * MINUTE),
                    ..permit(7, 10, 30)
                },
                Permit {
                    raw: true,
                    holds_pushes: true,
                    ..permit(8, 40, 70)
                },
            ]),
            runs: Section::Ready(vec![Run {
                id: "run-1".into(),
                key: "member-a".into(),
                project: "example".into(),
                role: None,
                kind: "cargo".into(),
                mode: "permit".into(),
                at: 12 * MINUTE,
                permit: Some(7),
                permit_from: Some(10 * MINUTE),
                light: true,
                shape: "cargo test".into(),
                load1: 3.0,
                idle: false,
                stuck: false,
                beat: None,
                unknown: None,
                ended: None,
                ended_how: None,
                seconds: None,
                status: None,
                stopped: None,
            }]),
            asks: Section::Ready(vec![Ask {
                id: "ask-1".into(),
                key: "member-b".into(),
                project: "example".into(),
                what: "画面の試験".into(),
                minutes: 20,
                light: false,
                kinds: vec!["vitest".into()],
                runs: None,
                per30: None,
                state: "waiting".into(),
                keeper: true,
                hold: None,
                outside: vec!["outside-kind".into()],
                load1: None,
                judged_at: None,
                asked_at: 15 * MINUTE,
                seen_at: 19 * MINUTE,
                permit_id: None,
                auto: false,
            }]),
            notices: Section::Ready(vec![Notice {
                id: 1,
                kind: "runOverCap".into(),
                at: 14 * MINUTE,
                key: Some("member-a".into()),
                run: Some("run-1".into()),
                permit: Some(7),
                ask: None,
            }]),
            auto: Section::Ready(Auto {
                on: true,
                kinds: vec!["cargo".into(), "vitest".into()],
                max_minutes: 20,
                max_runs: 8,
                max_per30: 8,
                load_below: 20,
                poll_seconds: 30,
                keeper_wait_minutes: 60,
            }),
            past: Section::Ready(Past {
                from: 0,
                until: 20 * MINUTE,
                permits: vec![],
                runs: vec![],
            }),
            hands: false,
        }
    }

    fn body() -> Vec<u8> {
        serde_json::to_vec(&board()).unwrap()
    }

    #[test]
    fn 見方は_path_で決まる() {
        assert_eq!(View::from_path("/"), View::Ring);
        assert_eq!(View::from_path(""), View::Ring);
        assert_eq!(View::from_path("/lanes"), View::Lanes);
        assert_eq!(View::from_path("/lanes/"), View::Lanes);
        assert_eq!(View::from_path("/road"), View::Road);
        assert_eq!(View::from_path("/else"), View::Ring);
        for view in View::ALL {
            assert_eq!(View::from_path(view.path()), view);
        }
    }

    #[test]
    fn 読めるまでは_loading_読めたら_ready() {
        let mut screen = Screen::new(Lang::Ja, "/");
        assert_eq!(screen.status().board, "loading");
        assert_eq!(screen.note().as_deref(), Some("今の様子を読んでいます…"));
        let id = screen.fetch();
        assert!(screen.answered(id, Ok(body())));
        let status = screen.status();
        assert_eq!(
            (status.lang, status.view, status.canvas, status.board),
            ("ja", "ring", "on", "ready")
        );
        assert_eq!(
            [
                status.permits,
                status.upcoming,
                status.runs,
                status.asks,
                status.notices,
                status.load
            ],
            ["1", "1", "1", "1", "1", "12.3"]
        );
        assert_eq!(screen.note(), None);
    }

    #[test]
    fn 読み直せなければ_前の物を残して訳を出す() {
        let mut screen = Screen::new(Lang::Ja, "/");
        let id = screen.fetch();
        assert!(screen.answered(id, Err(Failure::Answered(503))));
        assert_eq!(screen.status().board, "failed");
        assert_eq!(
            screen.note().as_deref(),
            Some("今の様子を読めません（画面のサーバーが 503 を返した）")
        );
        let id = screen.fetch();
        assert!(screen.answered(id, Ok(body())));
        let id = screen.fetch();
        assert!(screen.answered(id, Err(Failure::Unreachable)));
        assert_eq!(screen.status().board, "stale");
        assert!(screen.board().is_some());
        assert_eq!(
            screen.note().as_deref(),
            Some("読み直せません（画面のサーバーが答えない）。前に読めた物を出しています")
        );
        let id = screen.fetch();
        assert!(screen.answered(id, Ok(b"{".to_vec())));
        assert_eq!(
            screen.note().as_deref(),
            Some("読み直せません（答えを読めない）。前に読めた物を出しています")
        );
    }

    #[test]
    fn 遅れて届いた古い答えは捨てる() {
        let mut screen = Screen::new(Lang::En, "/");
        let (old, new) = (screen.fetch(), screen.fetch());
        assert!(screen.answered(new, Ok(body())));
        assert!(!screen.answered(old, Err(Failure::Unreachable)));
        assert_eq!(screen.status().board, "ready");
    }

    #[test]
    fn 見方を替える() {
        let mut screen = Screen::new(Lang::Ja, "/lanes");
        assert_eq!(screen.view, View::Lanes);
        assert_eq!(screen.go(View::Lanes), None);
        assert_eq!(screen.go(View::Ring), Some("/"));
        assert!(screen.moved("/lanes"));
        assert!(!screen.moved("/lanes"));
        assert_eq!(screen.status().view, "lanes");
    }
}
