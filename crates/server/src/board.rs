//! 画面が読むパス（`GET /api/board`）: resource-scheduler の今の様子を読み、控え、画面の形で返す。
//!
//! - 読むのは、画面が開いている間だけ: 問い合わせが来た時に、控えが古い組だけを読み直す。
//!   割り当て・回・頼みの列・知らせ・自動の範囲・過ぎた分は [`Keep::fast`]（5 秒）、線の値は [`Keep::lines`]（60 秒）。
//!   過ぎた分は、直近 30 分の窓に掛かる物（回は、窓より前に始まった物も落とさないように、2 時間前から読んで絞る）。
//! - 今の状態（load）だけは、画面が開いていなくても [`Keep::state`]（15 秒）ごとに読み、load の直近 60 分を memory に持つ
//!   （[`Reader::watch`]。resource-scheduler は load の過去を持たないので、ここで貯める。止めれば消える）。
//! - 聞けなかった答えも、同じ長さ控える（止まった resource-scheduler を責め続けない）。
//! - 節ごとに、読めた中身か訳を返す。どれかが読めなくても 200 で、読めた節は出す。
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use axum::Json;
use axum::extract::State as Shared;
use resource_scheduler_view_core::board::{
    Ask, Auto, Board, Lines, LoadPoint, Notice, PAST_WINDOW_MILLIS, Past, Permit, Run, State,
    remember,
};
use resource_scheduler_view_core::section::Section;
use resource_scheduler_view_core::text::Text;
use tokio::sync::Mutex;

use crate::upstream::Upstream;

/// 控える長さ。
#[derive(Clone, Copy, Debug)]
pub struct Keep {
    /// 今の状態を読む間（画面が開いていなくても読む）。
    pub state: Duration,
    /// 線の値。
    pub lines: Duration,
    /// 割り当て・回・頼みの列・知らせ・自動の範囲・過ぎた分。
    pub fast: Duration,
}

impl Default for Keep {
    fn default() -> Self {
        Self {
            state: Duration::from_secs(15),
            lines: Duration::from_secs(60),
            fast: Duration::from_secs(5),
        }
    }
}

/// 今の状態の控えと、load の直近の点。
#[derive(Debug)]
struct Sampled {
    read: Option<Instant>,
    state: Section<State>,
    load: Vec<LoadPoint>,
}

/// 一緒に読み直す組（5 秒の組）。
#[derive(Clone, Debug)]
struct Fast {
    permits: Section<Vec<Permit>>,
    runs: Section<Vec<Run>>,
    asks: Section<Vec<Ask>>,
    notices: Section<Vec<Notice>>,
    auto: Section<Auto>,
    past: Section<Past>,
}

type Slot<T> = Mutex<Option<(Instant, T)>>;

/// resource-scheduler を読み、控える所。
#[derive(Debug)]
pub struct Reader {
    upstream: Upstream,
    keep: Keep,
    sampled: Mutex<Sampled>,
    lines: Slot<Section<Lines>>,
    fast: Slot<Fast>,
    /// 5 秒の組の控えが古い（手の卓が書いた）。次の読みが、控えの新しさに依らず読み直す。
    stale: AtomicBool,
    /// 手の卓を入れて起こしてあるか（答えの `hands` に出す）。
    hands: bool,
}

impl Reader {
    /// `upstream` は聞く先（`http://<host>:<port>`）。
    pub fn new(upstream: &str, keep: Keep, hands: bool) -> Self {
        Self {
            upstream: Upstream::new(upstream),
            keep,
            sampled: Mutex::new(Sampled {
                read: None,
                // 読む前に出ることは無い（`state` が、読んでから返す）。
                state: Section::Failed(Text::new("upstream-unreadable")),
                load: Vec::new(),
            }),
            lines: Mutex::new(None),
            fast: Mutex::new(None),
            stale: AtomicBool::new(false),
            hands,
        }
    }

    /// 呼ぶ先（手の卓が書く時に使う）。
    pub(crate) fn upstream(&self) -> &Upstream {
        &self.upstream
    }

    /// 5 秒の組の控えを古いと印す（手の卓が書いた後、次の答えに新しい値を出す）。
    /// 控えの鍵は待たない（読み直しの最中でも、書いた答えをすぐ返す。最中の読みが書く前の値を控えても、印が残るので次が読み直す）。
    pub(crate) fn forget(&self) {
        self.stale.store(true, Ordering::Release);
    }

    /// 今の状態を [`Keep::state`] ごとに読み続ける（`reader` を持つ者が居なくなれば、終わる）。
    pub fn watch(reader: &Arc<Self>) {
        let every = reader.keep.state;
        let reader: Weak<Self> = Arc::downgrade(reader);
        tokio::spawn(async move {
            let mut tick = tokio::time::interval(every);
            tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            loop {
                tick.tick().await;
                let Some(reader) = reader.upgrade() else {
                    return;
                };
                let mut sampled = reader.sampled.lock().await;
                // 起きてすぐの問い合わせが先に読んでいたら、重ねて読まない（間の半分より新しい控えは、そのまま使う）。
                if sampled.read.is_none_or(|at| at.elapsed() >= every / 2) {
                    reader.sample(&mut sampled).await;
                }
            }
        });
    }

    /// 今の答え。
    pub async fn board(&self) -> Board {
        // 3 つの組は並べて読む（どれも [`crate::upstream::TIMEOUT`] の内に終わるので、server の上限を越えない）。
        let ((state, load), lines, fast) = tokio::join!(self.state(), self.lines(), self.fast());
        Board {
            as_of: now_millis(),
            state,
            load,
            lines,
            permits: fast.permits,
            runs: fast.runs,
            asks: fast.asks,
            notices: fast.notices,
            auto: fast.auto,
            past: fast.past,
            hands: self.hands,
        }
    }

    /// 今の状態と load の点（控えが新しければ、控え）。
    async fn state(&self) -> (Section<State>, Vec<LoadPoint>) {
        // 鍵を持ったまま読む: 控えの切れた時に同時に来た問い合わせと見回りが、重ねて聞かないため。
        let mut sampled = self.sampled.lock().await;
        if sampled
            .read
            .is_none_or(|at| at.elapsed() >= self.keep.state)
        {
            self.sample(&mut sampled).await;
        }
        (sampled.state.clone(), sampled.load.clone())
    }

    /// 今の状態を読み、load が在れば点を足す。
    async fn sample(&self, sampled: &mut Sampled) {
        let state = self.upstream.state().await;
        let now = now_millis();
        if let Ok(State {
            load1: Some(load1), ..
        }) = &state
        {
            remember(
                &mut sampled.load,
                LoadPoint {
                    at: now,
                    load1: *load1,
                },
                now,
            );
        }
        sampled.state = state.into();
        sampled.read = Some(Instant::now());
    }

    async fn lines(&self) -> Section<Lines> {
        let mut slot = self.lines.lock().await;
        if let Some((at, lines)) = &*slot
            && at.elapsed() < self.keep.lines
        {
            return lines.clone();
        }
        let lines: Section<Lines> = self.upstream.lines().await.into();
        *slot = Some((Instant::now(), lines.clone()));
        lines
    }

    async fn fast(&self) -> Fast {
        let mut slot = self.fast.lock().await;
        // 印は、読む前に下ろす（読む間に書かれたら、また立つ）。
        let stale = self.stale.swap(false, Ordering::AcqRel);
        if let Some((at, fast)) = &*slot
            && !stale
            && at.elapsed() < self.keep.fast
        {
            return fast.clone();
        }
        let until = now_millis();
        let up = &self.upstream;
        let (permits, runs, asks, notices, auto, past) = tokio::join!(
            up.permits(),
            up.runs(),
            up.asks(),
            up.notices(),
            up.auto(),
            up.past(until - PAST_WINDOW_MILLIS, until),
        );
        let fast = Fast {
            permits: permits.into(),
            runs: runs.into(),
            asks: asks.into(),
            notices: notices.into(),
            auto: auto.into(),
            past: past.into(),
        };
        *slot = Some((Instant::now(), fast.clone()));
        fast
    }
}

/// `GET /api/board`。
pub async fn board(Shared(reader): Shared<Arc<Reader>>) -> Json<Board> {
    Json(reader.board().await)
}

/// 今の時刻（UNIX のミリ秒）。
fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|d| i64::try_from(d.as_millis()).ok())
        .unwrap_or_default()
}
