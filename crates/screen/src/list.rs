//! 横の字の一覧の中身。`/api/board` の答えから、節（[`Group`]）と行（[`Row`]）の字を組む。
//!
//! 絵（canvas）に出す数は、全てここにも字で出す（絵が描けない時・読み上げ・検索のため）。組むのは字だけで、HTML には
//! `page.rs` が置く。時刻は、使う人の所の時刻（`offset_minutes` は UTC からの分。東へ正）で `HH:MM` と書く。
use resource_scheduler_view_core::board::{Ask, Auto, Board, Lines, Notice, Permit, Run, State};
use resource_scheduler_view_core::section::Section;

use crate::words::{Lang, join, known, t, t_with, text};

/// 一覧の節 1 つ。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    /// 節の id（`data-group` に書く。`now`・`permits`・`upcoming`・`runs`・`asks`・`notices`・`auto`・`lines`）。
    pub id: &'static str,
    pub title: String,
    /// 並ぶ物の数（数える節だけ）。
    pub count: Option<usize>,
    /// 行の代わりに出す字（読めなかった訳・「ありません」）。
    pub note: Option<String>,
    pub rows: Vec<Row>,
}

/// 一覧の行 1 つ。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Row {
    /// 頭（時刻の幅・項の名）。
    pub head: String,
    /// 中身（誰の物か・値）。
    pub body: String,
    /// 補い（何を流すか・命令の形）。
    pub sub: String,
    /// 印（軽い・push を待たせる など）。
    pub marks: Vec<String>,
}

impl Row {
    fn pair(head: &str, body: String) -> Self {
        Self {
            head: head.to_owned(),
            body,
            ..Self::default()
        }
    }
}

/// `millis`（UNIX のミリ秒）を、`offset_minutes` の所の `HH:MM` にする。
pub fn clock(millis: i64, offset_minutes: i32) -> String {
    let minutes = millis.div_euclid(60_000) + i64::from(offset_minutes);
    let of_day = minutes.rem_euclid(24 * 60);
    format!("{:02}:{:02}", of_day / 60, of_day % 60)
}

/// 小数 1 桁（load・コアの数）。
pub fn tenth(value: f64) -> String {
    format!("{value:.1}")
}

/// 一覧の全ての節。
pub fn groups(board: &Board, lang: Lang, offset_minutes: i32) -> Vec<Group> {
    let at = |millis: i64| clock(millis, offset_minutes);
    let now = board.as_of;
    let (current, upcoming) = match board.permits.by_ref() {
        Section::Ready(permits) => {
            let (current, upcoming): (Vec<&Permit>, Vec<&Permit>) =
                permits.iter().partition(|p| p.started(now));
            (Section::Ready(current), Section::Ready(upcoming))
        }
        Section::Failed(why) => (Section::Failed(why.clone()), Section::Failed(why)),
    };
    vec![
        state(lang, &board.state, board.lines.ready()),
        listed(lang, "permits", "group-permits", current, |p| {
            permit(lang, p, &at)
        }),
        listed(lang, "upcoming", "group-upcoming", upcoming, |p| {
            permit(lang, p, &at)
        }),
        listed(
            lang,
            "runs",
            "group-runs",
            board.runs.by_ref().map(refs),
            |r| run(lang, r, &at),
        ),
        listed(
            lang,
            "asks",
            "group-asks",
            board.asks.by_ref().map(refs),
            |a| ask(lang, a, &at),
        ),
        listed(
            lang,
            "notices",
            "group-notices",
            board.notices.by_ref().map(refs),
            |n| notice(lang, n, &at),
        ),
        fixed(lang, "auto", "group-auto", &board.auto, |a| auto(lang, a)),
        fixed(lang, "lines", "group-lines", &board.lines, |l| {
            lines(lang, l)
        }),
    ]
}

#[allow(clippy::ptr_arg)] // `Section<&Vec<T>>::map` に、そのまま渡す形。
fn refs<T>(items: &Vec<T>) -> Vec<&T> {
    items.iter().collect()
}

fn failed(lang: Lang, why: &resource_scheduler_view_core::text::Text) -> String {
    t_with(lang, "section-failed", &[("why", &text(lang, why))])
}

/// 数える節（物が並ぶ）。
fn listed<T>(
    lang: Lang,
    id: &'static str,
    title: &'static str,
    items: Section<Vec<&T>>,
    row: impl Fn(&T) -> Row,
) -> Group {
    let title = t(lang, title).to_owned();
    match items {
        Section::Ready(items) => Group {
            id,
            title,
            count: Some(items.len()),
            note: items.is_empty().then(|| t(lang, "none").to_owned()),
            rows: items.into_iter().map(row).collect(),
        },
        Section::Failed(why) => Group {
            id,
            title,
            count: None,
            note: Some(failed(lang, &why)),
            rows: vec![],
        },
    }
}

/// 数えない節（項と値の組が並ぶ）。
fn fixed<T>(
    lang: Lang,
    id: &'static str,
    title: &'static str,
    section: &Section<T>,
    rows: impl Fn(&T) -> Vec<Row>,
) -> Group {
    let (note, rows) = match section {
        Section::Ready(data) => (None, rows(data)),
        Section::Failed(why) => (Some(failed(lang, why)), vec![]),
    };
    Group {
        id,
        title: t(lang, title).to_owned(),
        count: None,
        note,
        rows,
    }
}

fn state(lang: Lang, state: &Section<State>, lines: Option<&Lines>) -> Group {
    fixed(lang, "now", "group-now", state, |s| {
        let unknown = || t(lang, "unknown").to_owned();
        let load = s.load1.map_or_else(unknown, |load| match lines {
            Some(lines) => t_with(
                lang,
                "load-of",
                &[
                    ("load", &tenth(load)),
                    ("limit", &lines.load_limit.to_string()),
                ],
            ),
            None => tenth(load),
        });
        let cores = match (s.used_cores, s.cores) {
            (Some(used), Some(cores)) => t_with(
                lang,
                "cores-of",
                &[("used", &tenth(used)), ("cores", &cores.to_string())],
            ),
            (Some(used), None) => tenth(used),
            (None, Some(cores)) => t_with(
                lang,
                "cores-of",
                &[("used", &unknown()), ("cores", &cores.to_string())],
            ),
            (None, None) => unknown(),
        };
        let measure = t(
            lang,
            if s.usable {
                "measure-usable"
            } else {
                "measure-unusable"
            },
        );
        vec![
            Row::pair(t(lang, "load"), load),
            Row::pair(t(lang, "cores"), cores),
            Row::pair(
                t(lang, "memory"),
                s.memory_pressure
                    .map_or_else(unknown, |level| level.to_string()),
            ),
            Row::pair(t(lang, "measure"), measure.to_owned()),
        ]
    })
}

fn who(lang: Lang, key: &str, project: &str) -> String {
    t_with(lang, "who", &[("key", key), ("project", project)])
}

fn limits(lang: Lang, runs: Option<u32>, per30: Option<u32>) -> Vec<String> {
    let mut marks = Vec::new();
    if let Some(runs) = runs {
        marks.push(t_with(lang, "mark-runs", &[("runs", &runs.to_string())]));
    }
    if let Some(per30) = per30 {
        marks.push(t_with(lang, "mark-per30", &[("runs", &per30.to_string())]));
    }
    marks
}

fn permit(lang: Lang, p: &Permit, at: &impl Fn(i64) -> String) -> Row {
    let mut marks = vec![t(lang, if p.light { "mark-light" } else { "mark-heavy" }).to_owned()];
    marks.extend(p.kinds.iter().cloned());
    marks.extend(limits(lang, p.runs, p.per30));
    if p.raw {
        marks.push(t(lang, "mark-raw").to_owned());
    }
    if p.holds_pushes {
        marks.push(t(lang, "mark-holds-pushes").to_owned());
    }
    if let Some(held) = p.held_until.filter(|held| *held > p.until) {
        marks.push(t_with(lang, "mark-held", &[("time", &at(held))]));
    }
    Row {
        head: t_with(
            lang,
            "span",
            &[("from", &at(p.from)), ("until", &at(p.until))],
        ),
        body: who(lang, &p.key, &p.project),
        sub: p.what.clone(),
        marks,
    }
}

fn run(lang: Lang, r: &Run, at: &impl Fn(i64) -> String) -> Row {
    let mut marks = vec![r.kind.clone(), known(lang, "mode", &r.mode)];
    if r.light {
        marks.push(t(lang, "mark-light").to_owned());
    }
    for (on, key) in [
        (r.idle, "mark-idle"),
        (r.stuck, "mark-stuck"),
        (r.unknown.is_some(), "mark-unknown"),
    ] {
        if on {
            marks.push(t(lang, key).to_owned());
        }
    }
    Row {
        head: t_with(lang, "since", &[("time", &at(r.at))]),
        body: who(lang, &r.key, &r.project),
        sub: r.shape.clone(),
        marks,
    }
}

fn ask(lang: Lang, a: &Ask, at: &impl Fn(i64) -> String) -> Row {
    let mut marks = vec![
        known(lang, "ask", &a.state),
        t_with(lang, "minutes", &[("minutes", &a.minutes.to_string())]),
        t(lang, if a.light { "mark-light" } else { "mark-heavy" }).to_owned(),
    ];
    marks.extend(a.kinds.iter().cloned());
    marks.extend(limits(lang, a.runs, a.per30));
    if a.keeper {
        marks.push(t(lang, "mark-keeper").to_owned());
    }
    if a.auto {
        marks.push(t(lang, "mark-auto").to_owned());
    }
    marks.extend(a.hold.iter().cloned());
    marks.extend(a.outside.iter().cloned());
    Row {
        head: t_with(lang, "since", &[("time", &at(a.asked_at))]),
        body: who(lang, &a.key, &a.project),
        sub: a.what.clone(),
        marks,
    }
}

fn notice(lang: Lang, n: &Notice, at: &impl Fn(i64) -> String) -> Row {
    let mut marks = Vec::new();
    marks.extend(n.run.iter().cloned());
    marks.extend(n.permit.iter().map(|id| format!("#{id}")));
    marks.extend(n.ask.iter().cloned());
    Row {
        head: at(n.at),
        body: known(lang, "notice", &n.kind),
        sub: n.key.clone().unwrap_or_default(),
        marks,
    }
}

fn auto(lang: Lang, a: &Auto) -> Vec<Row> {
    let minutes = |n: u32| t_with(lang, "minutes", &[("minutes", &n.to_string())]);
    let kinds = if a.kinds.is_empty() {
        t(lang, "auto-any").to_owned()
    } else {
        join(lang, &a.kinds)
    };
    vec![
        Row::pair(
            t(lang, "auto-state"),
            t(lang, if a.on { "auto-on" } else { "auto-off" }).to_owned(),
        ),
        Row::pair(t(lang, "auto-kinds"), kinds),
        Row::pair(t(lang, "auto-minutes"), minutes(a.max_minutes)),
        Row::pair(t(lang, "auto-runs"), a.max_runs.to_string()),
        Row::pair(t(lang, "auto-per30"), a.max_per30.to_string()),
        Row::pair(t(lang, "auto-load"), a.load_below.to_string()),
        Row::pair(
            t(lang, "auto-poll"),
            t_with(lang, "seconds", &[("seconds", &a.poll_seconds.to_string())]),
        ),
        Row::pair(t(lang, "auto-keeper"), minutes(a.keeper_wait_minutes)),
    ]
}

fn lines(lang: Lang, l: &Lines) -> Vec<Row> {
    let minutes = |n: u32| t_with(lang, "minutes", &[("minutes", &n.to_string())]);
    let seconds = |n: u32| t_with(lang, "seconds", &[("seconds", &n.to_string())]);
    vec![
        Row::pair(t(lang, "line-load-limit"), l.load_limit.to_string()),
        Row::pair(t(lang, "line-max-minutes"), minutes(l.max_minutes)),
        Row::pair(
            t(lang, "line-max-ahead"),
            t_with(lang, "hours", &[("hours", &l.max_ahead_hours.to_string())]),
        ),
        Row::pair(t(lang, "line-max-runs"), l.max_runs.to_string()),
        Row::pair(t(lang, "line-per30"), minutes(l.per30_minutes)),
        Row::pair(t(lang, "line-light-max"), l.light_max.to_string()),
        Row::pair(t(lang, "line-light-load"), l.light_load.to_string()),
        Row::pair(t(lang, "line-light-stop"), l.light_stop_load.to_string()),
        Row::pair(t(lang, "line-light-run"), seconds(l.light_run_seconds)),
        Row::pair(t(lang, "line-short-seconds"), seconds(l.short_seconds)),
        Row::pair(
            &t_with(
                lang,
                "line-short-count",
                &[("minutes", &l.short_window_minutes.to_string())],
            ),
            l.short_count.to_string(),
        ),
        Row::pair(t(lang, "line-short-load"), l.short_load.to_string()),
        Row::pair(t(lang, "line-hand-limit"), l.hand_limit.to_string()),
        Row::pair(t(lang, "line-running-max"), minutes(l.running_max_minutes)),
        Row::pair(t(lang, "line-blender"), seconds(l.blender_run_seconds)),
    ]
}

#[cfg(test)]
mod tests {
    use resource_scheduler_view_core::text::Text;

    use super::*;
    use crate::state::tests::board;

    fn group<'a>(groups: &'a [Group], id: &str) -> &'a Group {
        groups.iter().find(|g| g.id == id).unwrap()
    }

    #[test]
    fn 時刻は_使う人の所の時と分() {
        // 2027-01-01T04:05:00Z。
        let millis = 1_798_776_300_000;
        assert_eq!(clock(millis, 0), "04:05");
        assert_eq!(clock(millis, 9 * 60), "13:05");
        assert_eq!(clock(millis, -5 * 60), "23:05");
        assert_eq!(clock(millis + 59_999, 0), "04:05");
        assert_eq!(clock(-60_000, 0), "23:59");
    }

    #[test]
    fn 節の並びと_数() {
        let groups = groups(&board(), Lang::Ja, 0);
        let ids: Vec<_> = groups.iter().map(|g| g.id).collect();
        assert_eq!(
            ids,
            [
                "now", "permits", "upcoming", "runs", "asks", "notices", "auto", "lines"
            ]
        );
        let counts: Vec<_> = groups.iter().map(|g| g.count).collect();
        assert_eq!(
            counts,
            [
                None,
                Some(1),
                Some(1),
                Some(1),
                Some(1),
                Some(1),
                None,
                None
            ]
        );
        assert!(groups.iter().all(|g| g.note.is_none()));
        assert_eq!(group(&groups, "lines").rows.len(), 15);
        assert_eq!(group(&groups, "auto").rows.len(), 8);
    }

    #[test]
    fn 割り当ては_始まったかで今と先に分かれ_行に全ての字が出る() {
        let groups = groups(&board(), Lang::Ja, 0);
        let now = &group(&groups, "permits").rows[0];
        assert_eq!(now.head, "00:10–00:30");
        assert_eq!(now.body, "member-a（example）");
        assert_eq!(now.sub, "試験一式");
        assert_eq!(
            now.marks,
            [
                "軽い",
                "cargo",
                "4 回まで",
                "30 分に 4 回まで",
                "回が流れているので 00:35 まで空けない"
            ]
        );
        let later = &group(&groups, "upcoming").rows[0];
        assert_eq!(later.head, "00:40–01:10");
        assert_eq!(later.marks, ["重い", "素で打つ", "push を待たせる"]);
    }

    #[test]
    fn 回と頼みと知らせの行() {
        let en = groups(&board(), Lang::En, 0);
        let run = &group(&en, "runs").rows[0];
        assert_eq!(run.head, "since 00:12");
        assert_eq!(run.body, "member-a (example)");
        assert_eq!(run.sub, "cargo test");
        assert_eq!(run.marks, ["cargo", "in a permit", "light"]);
        let ask = &group(&en, "asks").rows[0];
        assert_eq!(
            ask.marks,
            [
                "waiting",
                "20 min",
                "heavy",
                "vitest",
                "waiting for the keeper",
                "outside-kind"
            ]
        );
        let notice = &group(&en, "notices").rows[0];
        assert_eq!(notice.head, "00:14");
        assert_eq!(notice.body, "A run went over its time cap");
        assert_eq!(notice.sub, "member-a");
        assert_eq!(notice.marks, ["run-1", "#7"]);
    }

    #[test]
    fn 今の様子は_load_と線を並べる() {
        let groups = groups(&board(), Lang::Ja, 0);
        let now = group(&groups, "now");
        let pairs: Vec<_> = now
            .rows
            .iter()
            .map(|r| (r.head.as_str(), r.body.as_str()))
            .collect();
        assert_eq!(
            pairs,
            [
                ("load（1 分）", "12.3（割り当てない線 50）"),
                ("使っているコア", "3.5 / 10"),
                ("memory pressure の段", "1"),
                ("計測", "判じに使える"),
            ]
        );
    }

    #[test]
    fn 読めなかった節は訳を出し_空の節は_ありませんと出す() {
        let mut board = board();
        board.permits = Section::Failed(Text::new("upstream-unreachable"));
        board.runs = Section::Ready(vec![]);
        board.lines = Section::Failed(Text::new("lines-not-set"));
        let groups = groups(&board, Lang::Ja, 0);
        for id in ["permits", "upcoming"] {
            let g = group(&groups, id);
            assert_eq!(g.count, None);
            assert_eq!(
                g.note.as_deref(),
                Some("読めません（resource-scheduler につながらない）")
            );
            assert!(g.rows.is_empty());
        }
        let runs = group(&groups, "runs");
        assert_eq!(
            (runs.count, runs.note.as_deref()),
            (Some(0), Some("ありません"))
        );
        assert_eq!(
            group(&groups, "lines").note.as_deref(),
            Some("読めません（線の値がまだ置かれていない）")
        );
        // 線の値が無ければ、load は数だけ。
        assert_eq!(group(&groups, "now").rows[0].body, "12.3");
    }
}
