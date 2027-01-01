//! resource-scheduler を呼ぶ所（決まりは [`super`]）。使うのは、読む操作 8 つと、手の卓の書く操作 3 つ（`SetAuto`・`PutScope`・`TakeNotice`）。
//!
//! 生成した client の型を、芯の型（[`resource_scheduler_view_core::board`]）に写す。生成した client は、答えに無い要る欄を
//! 空の字・1970-01-01・0 で埋めるので（`serde_util.rs` の `*_correct_errors`）、Key と id の字・時刻（0 も）・数（負の数）を
//! 確かめ、合わなければ読めない答えとする。決まった字（種・状態など）は、知らない字も受けて、そのまま運ぶ。
use aws_smithy_types::DateTime;
use axum::http::StatusCode;
use resource_scheduler_client::types;
use resource_scheduler_view_core::board::{
    Ask, Auto, Lines, NamedCores, Notice, PAST_LOOKBACK_MILLIS, Past, Permit, Run, Source, State,
};
use resource_scheduler_view_core::hands::Scope;
use resource_scheduler_view_core::text::Text;

use super::{Upstream, ask, millis};

/// 操作を 1 つ呼ぶ（`Host` を付け替えて送り、聞けなければ決まった訳にする）。
macro_rules! call {
    ($upstream:expr, $operation:ident $(, $set:ident($value:expr))*) => {
        $upstream
            .client
            .$operation()
            $(.$set($value))*
            .customize()
            .mutate_request(ask())
            .send()
            .await
            .map_err(|e| $upstream.reason(&e))
    };
}

impl Upstream {
    /// 今の状態（`GetState`）。
    pub async fn state(&self) -> Result<State, Text> {
        let out = call!(self, get_state)?;
        let bad = || self.unreadable("GetState");
        Ok(State {
            at: time(&out.now).ok_or_else(bad)?,
            usable: out.usable,
            load1: out.load1,
            cores: maybe(out.cores, count).ok_or_else(bad)?,
            used_cores: out.used_cores,
            memory_pressure: out.memory_pressure,
            sources: out
                .sources
                .into_iter()
                .map(|s| Source {
                    name: s.name,
                    status: s.status.as_str().to_owned(),
                    seconds: s.seconds,
                })
                .collect(),
            containers: out.containers.into_iter().map(cores).collect(),
            processes: out.processes.into_iter().map(cores).collect(),
            metrics_error: out.metrics_error,
        })
    }

    /// 線の値（`GetLines`）。resource-scheduler がまだ受けていなければ、その訳（`lines-not-set`）。
    pub async fn lines(&self) -> Result<Lines, Text> {
        let out = call!(self, get_lines)?;
        let Some(l) = out.lines else {
            return Err(Text::new("lines-not-set"));
        };
        let lines = (|| {
            Some(Lines {
                max_minutes: count(l.max_minutes)?,
                max_ahead_hours: count(l.max_ahead_hours)?,
                load_limit: count(l.load_limit)?,
                short_seconds: count(l.short_seconds)?,
                short_window_minutes: count(l.short_window_minutes)?,
                short_count: count(l.short_count)?,
                short_load: count(l.short_load)?,
                hand_limit: count(l.hand_limit)?,
                running_max_minutes: count(l.running_max_minutes)?,
                light_max: count(l.light_max)?,
                light_load: count(l.light_load)?,
                light_stop_load: count(l.light_stop_load)?,
                light_run_seconds: count(l.light_run_seconds)?,
                max_runs: count(l.max_runs)?,
                per30_minutes: count(l.per30_minutes)?,
                blender_run_seconds: count(l.blender_run_seconds)?,
            })
        })();
        // 画面が割り算に使う 3 つ（1 周の長さ・輪の本数・load の上限）は、0 も読めない答えとする（欠けた欄は 0 で埋まる）。
        lines
            .filter(|l| l.max_minutes > 0 && l.light_max > 0 && l.load_limit > 0)
            .ok_or_else(|| self.unreadable("GetLines"))
    }

    /// 空けていない割り当て（`ListPermits`）。
    pub async fn permits(&self) -> Result<Vec<Permit>, Text> {
        let out = call!(self, list_permits)?;
        out.permits
            .into_iter()
            .map(permit)
            .collect::<Option<_>>()
            .ok_or_else(|| self.unreadable("ListPermits"))
    }

    /// 流れている回（`ListRuns`）。
    pub async fn runs(&self) -> Result<Vec<Run>, Text> {
        let out = call!(self, list_runs)?;
        out.runs
            .into_iter()
            .map(run)
            .collect::<Option<_>>()
            .ok_or_else(|| self.unreadable("ListRuns"))
    }

    /// 頼みの列（`ListAsks`）。
    pub async fn asks(&self) -> Result<Vec<Ask>, Text> {
        let out = call!(self, list_asks)?;
        out.asks
            .into_iter()
            .map(asked)
            .collect::<Option<_>>()
            .ok_or_else(|| self.unreadable("ListAsks"))
    }

    /// 知らせ（`ListNotices`）。
    pub async fn notices(&self) -> Result<Vec<Notice>, Text> {
        let out = call!(self, list_notices)?;
        out.notices
            .into_iter()
            .map(notice)
            .collect::<Option<_>>()
            .ok_or_else(|| self.unreadable("ListNotices"))
    }

    /// 自動の割り当ての入り切りと範囲（`GetScope`）。
    pub async fn auto(&self) -> Result<Auto, Text> {
        let out = call!(self, get_scope)?;
        let s = out.scope;
        (|| {
            Some(Auto {
                on: out.auto,
                kinds: kinds(&s.kinds),
                max_minutes: count(s.max_minutes)?,
                max_runs: count(s.max_runs)?,
                max_per30: count(s.max_per30)?,
                load_below: count(s.load_below)?,
                poll_seconds: count(s.poll_seconds)?,
                keeper_wait_minutes: count(s.keeper_wait_minutes)?,
            })
        })()
        .ok_or_else(|| self.unreadable("GetScope"))
    }

    /// 過ぎた分（`ListHistory`）。窓は `from` から `until`（UNIX のミリ秒）。
    ///
    /// resource-scheduler は、始まりが読む窓の中の回だけを返すので、[`PAST_LOOKBACK_MILLIS`] だけ前から読み、
    /// 窓に掛かる物に絞る（[`Past::trim`]）。
    pub async fn past(&self, from: i64, until: i64) -> Result<Past, Text> {
        let out = call!(
            self,
            list_history,
            from(DateTime::from_millis(from - PAST_LOOKBACK_MILLIS)),
            until(DateTime::from_millis(until))
        )?;
        let mut past = (|| {
            Some(Past {
                from,
                until,
                permits: out
                    .permits
                    .into_iter()
                    .map(permit_record)
                    .collect::<Option<_>>()?,
                runs: out
                    .runs
                    .into_iter()
                    .map(run_record)
                    .collect::<Option<_>>()?,
            })
        })()
        .ok_or_else(|| self.unreadable("ListHistory"))?;
        past.trim();
        Ok(past)
    }
}

/// 書く操作を 1 つ呼ぶ。resource-scheduler が断った時（4xx と、その訳の字）は、状態と訳をそのまま返す。
/// ほかの落ち（つながらない・時間切れ・5xx・読めない答え）は 502 と、決まった訳。
macro_rules! write {
    ($upstream:expr, $operation:ident $(, $set:ident($value:expr))*) => {
        $upstream
            .client
            .$operation()
            $(.$set($value))*
            .customize()
            .mutate_request(ask())
            .send()
            .await
            .map_err(|e| {
                use aws_smithy_types::error::metadata::ProvideErrorMetadata;
                let status = e
                    .raw_response()
                    .and_then(|r| StatusCode::from_u16(r.status().as_u16()).ok())
                    .filter(StatusCode::is_client_error);
                let said = e
                    .as_service_error()
                    .and_then(|e| e.message())
                    .filter(|m| !m.is_empty())
                    .map(str::to_owned);
                // 記録に書くのは、読む操作と同じ（状態と型の名まで）。
                let reason = $upstream.reason(&e);
                match (status, said) {
                    (Some(status), Some(said)) => (status, Text::plain(said)),
                    _ => (StatusCode::BAD_GATEWAY, reason),
                }
            })
    };
}

impl Upstream {
    /// 自動を止める・戻す（`SetAuto`）。`by` は、記録に残す名。
    pub async fn set_auto(&self, on: bool, by: &str) -> Result<(), (StatusCode, Text)> {
        write!(self, set_auto, on(on), by(by)).map(|_| ())
    }

    /// 自動の範囲を置く（`PutScope`）。
    pub async fn put_scope(&self, scope: &Scope, by: &str) -> Result<(), (StatusCode, Text)> {
        let number = |n: u32| i32::try_from(n).unwrap_or(i32::MAX);
        let built = types::Scope::builder()
            .set_kinds(Some(
                scope
                    .kinds
                    .iter()
                    .map(|k| types::Kind::from(k.as_str()))
                    .collect(),
            ))
            .max_minutes(number(scope.max_minutes))
            .max_runs(number(scope.max_runs))
            .max_per30(number(scope.max_per30))
            .load_below(number(scope.load_below))
            .poll_seconds(number(scope.poll_seconds))
            .keeper_wait_minutes(number(scope.keeper_wait_minutes))
            .build()
            .map_err(|_| (StatusCode::BAD_REQUEST, Text::new("hands-body")))?;
        write!(self, put_scope, scope(built), by(by)).map(|_| ())
    }

    /// 知らせを受け取った事にする（`TakeNotice`）。この呼びで受け取ったか。
    pub async fn take_notice(&self, id: i64, by: &str) -> Result<bool, (StatusCode, Text)> {
        write!(self, take_notice, id(id), by(by)).map(|out| out.taken)
    }
}

fn cores(named: types::NamedCores) -> NamedCores {
    NamedCores {
        name: named.name,
        cores: named.cores,
    }
}

fn kinds(kinds: &[types::Kind]) -> Vec<String> {
    kinds.iter().map(|k| k.as_str().to_owned()).collect()
}

fn permit(p: types::Permit) -> Option<Permit> {
    Some(Permit {
        id: Some(p.id),
        key: filled(p.key)?,
        project: p.project,
        what: p.what,
        from: time(&p.from)?,
        until: time(&p.until)?,
        light: p.light,
        raw: p.raw,
        holds_pushes: p.holds_pushes,
        kinds: kinds(&p.kinds),
        runs: maybe(p.runs, count)?,
        per30: maybe(p.per30, count)?,
        held_until: maybe(p.held_until.as_ref(), time)?,
        removed: None,
        removed_how: None,
    })
}

fn permit_record(p: types::PermitRecord) -> Option<Permit> {
    Some(Permit {
        id: None,
        key: filled(p.key)?,
        project: p.project,
        what: p.what,
        from: time(&p.from)?,
        until: time(&p.until)?,
        light: p.light.unwrap_or(false),
        raw: p.raw.unwrap_or(false),
        holds_pushes: p.holds_pushes.unwrap_or(false),
        kinds: kinds(p.kinds.as_deref().unwrap_or_default()),
        runs: maybe(p.runs, count)?,
        per30: maybe(p.per30, count)?,
        held_until: None,
        removed: maybe(p.removed.as_ref(), time)?,
        removed_how: p.removed_how.map(|how| how.as_str().to_owned()),
    })
}

fn run(r: types::Run) -> Option<Run> {
    Some(Run {
        id: filled(r.id)?,
        key: filled(r.key)?,
        project: r.project,
        role: r.role,
        kind: r.kind,
        mode: r.mode.as_str().to_owned(),
        at: time(&r.at)?,
        permit: r.permit,
        permit_from: maybe(r.permit_from.as_ref(), time)?,
        light: r.light,
        shape: r.shape,
        load1: r.load1,
        idle: r.idle,
        stuck: r.stuck,
        beat: maybe(r.beat.as_ref(), time)?,
        unknown: maybe(r.unknown.as_ref(), time)?,
        ended: maybe(r.ended.as_ref(), time)?,
        ended_how: r.ended_how.map(|how| how.as_str().to_owned()),
        seconds: r.seconds,
        status: r.status,
        stopped: r.stopped,
    })
}

fn run_record(r: types::RunRecord) -> Option<Run> {
    Some(Run {
        id: filled(r.id)?,
        key: filled(r.key)?,
        project: r.project,
        role: r.role,
        kind: r.kind,
        mode: r.mode.as_str().to_owned(),
        at: time(&r.at)?,
        permit: None,
        permit_from: maybe(r.permit_from.as_ref(), time)?,
        light: r.light.unwrap_or(false),
        shape: r.shape,
        load1: r.load1.unwrap_or(0.0),
        idle: r.idle.unwrap_or(false),
        stuck: r.stuck.unwrap_or(false),
        beat: maybe(r.beat.as_ref(), time)?,
        unknown: None,
        ended: maybe(r.ended.as_ref(), time)?,
        ended_how: r.ended_how.map(|how| how.as_str().to_owned()),
        seconds: r.seconds,
        status: r.status,
        stopped: r.stopped,
    })
}

fn asked(a: types::Ask) -> Option<Ask> {
    Some(Ask {
        id: filled(a.id)?,
        key: filled(a.key)?,
        project: a.project,
        what: a.what,
        minutes: count(a.minutes)?,
        light: a.light,
        kinds: kinds(&a.kinds),
        runs: maybe(a.runs, count)?,
        per30: maybe(a.per30, count)?,
        state: a.state.as_str().to_owned(),
        keeper: a.keeper,
        hold: a.hold.map(|hold| hold.as_str().to_owned()),
        outside: a.outside.iter().map(|o| o.as_str().to_owned()).collect(),
        load1: a.load1,
        judged_at: maybe(a.judged_at.as_ref(), time)?,
        asked_at: time(&a.asked_at)?,
        seen_at: time(&a.seen_at)?,
        permit_id: a.permit_id,
        auto: a.auto,
    })
}

fn notice(n: types::Notice) -> Option<Notice> {
    Some(Notice {
        id: n.id,
        kind: n.kind.as_str().to_owned(),
        at: time(&n.at)?,
        key: n.key,
        run: n.run.map(|r| r.id),
        permit: n.permit.map(|p| p.id),
        ask: n.ask.map(|a| a.id),
    })
}

/// 時刻（ミリ秒）。生成した client が埋めた 1970-01-01（0）は、欄の無い答えとして読まない。
fn time(at: &DateTime) -> Option<i64> {
    millis(at).filter(|&ms| ms != 0)
}

/// 空でない字（生成した client が埋めた空の字は、欄の無い答えとして読まない）。
fn filled(text: String) -> Option<String> {
    (!text.is_empty()).then_some(text)
}

/// 無くてもよい欄: 無ければ無いまま、在れば `read` で確かめる（合わなければ、全体が `None`）。
fn maybe<T, U>(value: Option<T>, read: impl FnOnce(T) -> Option<U>) -> Option<Option<U>> {
    match value {
        Some(value) => read(value).map(Some),
        None => Some(None),
    }
}

/// 負でない数。
fn count(n: i32) -> Option<u32> {
    u32::try_from(n).ok()
}
