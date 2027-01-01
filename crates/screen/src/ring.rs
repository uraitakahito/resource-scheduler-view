//! 時計の輪（`/`）の絵。ブラウザには触れない（native で試験する）。
//!
//! 時計の文字盤に、割り当てを時刻の位置の弧で描く。1 周は、割り当ての長さの上限（線の値 `maxMinutes`。今は 60 分なので、
//! 分針と同じ読み方になる）。針が今で、針から時計回りに 1 周の 3/4 が先、針の後ろの 1/4 が過ぎた分（薄い弧）。
//!
//! - **輪の本数**は、軽い割り当てを重ねてよい数（線の値 `lightMax`）。軽い割り当ては輪 1 本の細い弧、重い割り当ては
//!   全ての輪を占める太い弧。
//! - **中心の光**は 1 分の load。線の値（`lightLoad`・`lightStopLoad`・`loadLimit`）を越えるごとに、青緑 → 黄 → 赤へ寄り、
//!   脈が速くなる。
//! - **頼み**は、輪の外の点線の弧（針から、待っている順に、頼んだ長さずつ）。いつ置かれるかは決まっていないので、位置は
//!   時刻でなく「これだけの長さが待っている」を表す。
//! - **流れている回**は粒。割り当ての内の回は、その弧の上を走り、割り当ての外の回（短い物・push の確かめ）は、内側を回る。
//!
//! 字（Key・目盛り・load の数）は、位置だけをここで決め、HTML で重ねる（[`Label`]）。
use std::f32::consts::TAU;

use resource_scheduler_view_core::board::{Board, Lines};

use crate::paint::{Arc, CALM, Color, HEAVY, HOT, LIGHT, Patch, Quad, Shape, mix};

const MINUTE: i64 = 60_000;

/// 線の値が読めない時の 1 周（分）。
const DEFAULT_PERIOD_MINUTES: u32 = 60;
/// 針の後ろに出す、過ぎた分（1 周の内の割合）。
const BEHIND: f64 = 0.25;

/// 絵の半分の幅（canvas の短い辺を 1 として）。下の半径は、これを 1 とした比。
const FIT: f32 = 0.47;
/// 割り当ての輪の外と内。
const OUTER: f32 = 0.74;
const INNER: f32 = 0.46;
/// 輪どうしの隙間の半分。
const GAP: f32 = 0.012;
/// 頼みの点線の輪。
const ASK_INNER: f32 = 0.785;
const ASK_OUTER: f32 = 0.825;
/// 目盛り（短い線）と、目盛りの字。
const TICK_INNER: f32 = 0.88;
const TICK_OUTER: f32 = 0.905;
const TICK_LABEL: f32 = 0.975;
/// 針。
const HAND_INNER: f32 = 0.30;
const HAND_OUTER: f32 = 0.86;
/// 割り当ての外の回の粒が回る半径。
const FREE_RUNS: f32 = 0.38;

/// 線の中ほど（`lightStopLoad`）の光の色（黄）。
pub const WARM: Color = [1.0, 0.82, 0.30, 1.0];
const WHITE: Color = [0.85, 0.92, 1.0, 1.0];

/// 絵の元。
pub struct Input<'a> {
    pub board: &'a Board,
    /// canvas の CSS の大きさ。
    pub width: f32,
    pub height: f32,
    /// 今（UNIX のミリ秒）。針の位置。
    pub now: i64,
    /// 使う人の所の時差（UTC からの分）。
    pub offset_minutes: i32,
    /// 動きに使う時刻（秒）。動きを抑える時は 0 のまま渡す。
    pub seconds: f64,
    /// 中心の光に出す load（値の替わりを滑らかに見せる時に、間の値を渡す）。無ければ、読んだ値。
    pub load: Option<f64>,
}

/// 絵に重ねる字 1 つ（真ん中の位置。CSS の px）。
#[derive(Clone, Debug, PartialEq)]
pub struct Label {
    pub x: f32,
    pub y: f32,
    pub text: String,
    /// `tick`（目盛り）・`key`（割り当てのメンバー）・`ask`（頼みのメンバー）・`load`（中心の数）。
    pub kind: &'static str,
}

/// 描く物と、その数。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scene {
    pub quads: Vec<Quad>,
    /// 角を名指した四辺形（奥行きの道だけが使う）。
    pub patches: Vec<Patch>,
    pub labels: Vec<Label>,
    /// 弧にした割り当ての数（今・先・過ぎた分のうち、見える所が在る物）。
    pub permits: usize,
    /// 点線にした頼みの数。
    pub asks: usize,
    /// 粒にした回の数。
    pub runs: usize,
    /// 輪の本数。
    pub tracks: usize,
    /// 動く物（脈・粒）が在る。
    pub animated: bool,
}

/// 1 周の長さ（ミリ秒）。
pub fn period(lines: Option<&Lines>) -> i64 {
    i64::from(
        lines
            .map_or(DEFAULT_PERIOD_MINUTES, |l| l.max_minutes)
            .max(1),
    ) * MINUTE
}

/// 時刻の角（上が 0 で時計回りのラジアン。0 以上 2π 未満）。`period` が 60 分なら、分針の位置。
pub fn angle(at: i64, period: i64, offset_minutes: i32) -> f32 {
    let local = at + i64::from(offset_minutes) * MINUTE;
    (local.rem_euclid(period) as f64 / period as f64 * f64::from(TAU)) as f32
}

/// 軽い割り当てを、輪に割り振る（始まりの順に、空いているいちばん外の輪へ）。重い割り当ては `None`（全ての輪を占める）。
/// `spans` は（始まり・終わり・軽いか）で、始まりの順。空いている輪が無ければ、いちばん外の輪に重ねる。
pub fn assign(spans: &[(i64, i64, bool)], tracks: usize) -> Vec<Option<usize>> {
    let mut busy_until = vec![i64::MIN; tracks.max(1)];
    spans
        .iter()
        .map(|&(from, until, light)| {
            light.then(|| {
                let track = busy_until.iter().position(|&end| end <= from).unwrap_or(0);
                busy_until[track] = busy_until[track].max(until);
                track
            })
        })
        .collect()
}

/// load の色と、脈の速さ（ラジアン毎秒）。線の値が読めなければ、静かな色。
pub fn tint(load: f64, lines: Option<&Lines>) -> (Color, f32) {
    let Some(lines) = lines else {
        return (CALM, 1.2);
    };
    let (light, stop, limit) = (
        f64::from(lines.light_load),
        f64::from(lines.light_stop_load),
        f64::from(lines.load_limit),
    );
    let between = |from: f64, to: f64| ((load - from) / (to - from).max(f64::EPSILON)) as f32;
    if load < light {
        (CALM, 1.2)
    } else if load < stop {
        (mix(CALM, WARM, between(light, stop)), 2.4)
    } else if load < limit {
        (mix(WARM, HOT, between(stop, limit)), 4.0)
    } else {
        (HOT, 6.5)
    }
}

/// 割り当て 1 つの、見える所。
struct Span<'a> {
    from: i64,
    until: i64,
    light: bool,
    key: &'a str,
    id: Option<i64>,
}

/// 時計の輪の絵を作る。
pub fn ring(input: &Input) -> Scene {
    let board = input.board;
    let lines = board.lines.ready();
    let period = period(lines);
    let tracks = lines.map_or(1, |l| l.light_max.max(1) as usize);
    let (cx, cy) = (input.width / 2.0, input.height / 2.0);
    let half = input.width.min(input.height) * FIT;
    let now = input.now;
    let window = (
        now - (period as f64 * BEHIND) as i64,
        now + (period as f64 * (1.0 - BEHIND)) as i64,
    );
    let at = |time: i64| angle(time, period, input.offset_minutes);
    let point = |radius: f32, angle: f32| {
        (
            cx + half * radius * angle.sin(),
            cy - half * radius * angle.cos(),
        )
    };
    let quad = |arc: Arc, color: Color, shape: Shape| Quad {
        x: cx,
        y: cy,
        half_w: half,
        half_h: half,
        color,
        shape,
        pulse: 0.0,
        arc,
    };
    let span = |from: i64, until: i64, inner: f32, outer: f32| Arc {
        from: at(from),
        sweep: ((until - from) as f64 / period as f64 * f64::from(TAU)).min(f64::from(TAU)) as f32,
        inner,
        outer,
    };
    let faded = |color: Color, alpha: f32| [color[0], color[1], color[2], alpha];
    let mut scene = Scene {
        tracks,
        ..Scene::default()
    };

    // 輪の縁の淡い線と、目盛り。
    let band = (OUTER - INNER) / tracks as f32;
    for n in 0..=tracks {
        let radius = OUTER - band * n as f32;
        let circle = Arc {
            from: 0.0,
            sweep: TAU,
            inner: radius,
            outer: radius,
        };
        scene
            .quads
            .push(quad(circle, faded(WHITE, 0.10), Shape::Arc));
    }
    for n in 0..12 {
        let quarter = n % 3 == 0;
        let tick = Arc {
            from: TAU * n as f32 / 12.0,
            sweep: 0.0,
            inner: TICK_INNER - if quarter { 0.012 } else { 0.0 },
            outer: TICK_OUTER + if quarter { 0.012 } else { 0.0 },
        };
        scene.quads.push(quad(
            tick,
            faded(WHITE, if quarter { 0.75 } else { 0.35 }),
            Shape::Arc,
        ));
        // 字は、1 周が 60 分の時だけ（ほかの長さでは、位置が時計の分と揃わない）。
        if quarter && period == 60 * MINUTE {
            let minutes = period / MINUTE * n / 12;
            let (x, y) = point(TICK_LABEL, tick.from);
            scene.labels.push(Label {
                x,
                y,
                text: format!("{:02}", minutes % 60),
                kind: "tick",
            });
        }
    }

    // 割り当て: 空けていない物と、過ぎた分（空けた・終わった物）。
    let mut spans: Vec<Span> = board
        .permits
        .ready()
        .into_iter()
        .flatten()
        .map(|p| Span {
            from: p.from,
            until: p.until,
            light: p.light,
            key: &p.key,
            id: p.id,
        })
        .collect();
    let past: Vec<Span> = board
        .past
        .ready()
        .into_iter()
        .flat_map(|past| &past.permits)
        .filter(|p| !spans.iter().any(|s| s.key == p.key && s.from == p.from))
        .map(|p| Span {
            from: p.from,
            until: p.removed.map_or(p.until, |removed| removed.min(p.until)),
            light: p.light,
            key: &p.key,
            id: p.id,
        })
        .collect();
    spans.extend(past);
    spans.sort_by_key(|s| s.from);
    let rings = assign(
        &spans
            .iter()
            .map(|s| (s.from, s.until, s.light))
            .collect::<Vec<_>>(),
        tracks,
    );
    // 回の粒が走る所: 割り当ての番号 → （見える始まり・半径）。
    // 輪の間のすき間。輪が多くて細い時は、弧が消えないように狭める。
    let gap = GAP.min(band * 0.15);
    let mut lanes: Vec<(i64, i64, f32)> = Vec::new();
    for (s, track) in spans.iter().zip(&rings) {
        let (from, until) = (s.from.max(window.0), s.until.min(window.1));
        if until <= from {
            continue;
        }
        scene.permits += 1;
        let (inner, outer, color) = match track {
            Some(track) => {
                let outer = OUTER - band * *track as f32;
                (outer - band + gap, outer - gap, LIGHT)
            }
            None => (INNER + gap, OUTER - gap, HEAVY),
        };
        // 過ぎた分は薄く、これからの分は明るく。
        if from < now {
            let arc = span(from, until.min(now), inner, outer);
            scene.quads.push(quad(arc, faded(color, 0.22), Shape::Arc));
        }
        if until > now {
            let arc = span(from.max(now), until, inner, outer);
            scene.quads.push(quad(arc, color, Shape::Arc));
        }
        let middle = if until > now {
            (from.max(now) + until) / 2
        } else {
            (from + until) / 2
        };
        let (x, y) = point((inner + outer) / 2.0, at(middle));
        scene.labels.push(Label {
            x,
            y,
            text: s.key.to_owned(),
            kind: "key",
        });
        if let Some(id) = s.id {
            lanes.push((id, from, (inner + outer) / 2.0));
        }
    }

    // 頼み: 輪の外の点線。針から、待っている順に、頼んだ長さずつ。
    let mut cursor = now;
    for ask in board.asks.ready().into_iter().flatten() {
        let from = cursor;
        cursor += i64::from(ask.minutes) * MINUTE;
        let until = cursor.min(window.1);
        if until <= from {
            continue;
        }
        scene.asks += 1;
        let color = if ask.light { LIGHT } else { HEAVY };
        scene.quads.push(quad(
            span(from, until, ASK_INNER, ASK_OUTER),
            faded(color, 0.8),
            Shape::Dashed,
        ));
        let (x, y) = point(ASK_OUTER + 0.045, at((from + until) / 2));
        scene.labels.push(Label {
            x,
            y,
            text: ask.key.clone(),
            kind: "ask",
        });
    }

    // 針（今）。
    let hand = Arc {
        from: at(now),
        sweep: 0.0,
        inner: HAND_INNER,
        outer: HAND_OUTER,
    };
    scene.quads.push(quad(hand, faded(WHITE, 0.9), Shape::Arc));

    // 流れている回の粒。
    let grain = |x: f32, y: f32, color: Color| Quad {
        x,
        y,
        half_w: half * 0.034,
        half_h: half * 0.034,
        color,
        shape: Shape::Orb,
        pulse: 0.0,
        arc: Arc::default(),
    };
    let running = board
        .runs
        .ready()
        .into_iter()
        .flatten()
        .filter(|run| run.ended.is_none());
    for (n, run) in running.enumerate() {
        scene.runs += 1;
        let lane = run
            .permit
            .and_then(|id| lanes.iter().find(|lane| lane.0 == id));
        let (radius, angle) = match lane {
            // 割り当ての弧の、過ぎた所を、始まりから針へ走る。
            Some(&(_, from, radius)) => {
                let from = from.max(run.at).min(now);
                let phase = (input.seconds * 0.22 + n as f64 * 0.37).fract();
                let time = from + ((now - from) as f64 * phase) as i64;
                (radius, at(time))
            }
            // 割り当ての外の回は、内側を回る。
            None => {
                let phase = (input.seconds * 0.07 + n as f64 * 0.31).fract();
                (FREE_RUNS, TAU * phase as f32)
            }
        };
        let (x, y) = point(radius, angle);
        let color = if lane.is_some() { WHITE } else { CALM };
        scene.quads.push(grain(x, y, color));
    }

    // 中心の光（1 分の load）。
    let read = board.state.ready().and_then(|state| state.load1);
    // 読めた時だけ描く。`input.load` は、読んだ値へ寄せている途中の値（在れば、光はそちらで描く）。
    if let Some(read) = read {
        let load = input.load.unwrap_or(read);
        let pressure = lines.map_or(0.0, |l| {
            (load / f64::from(l.load_limit.max(1))).clamp(0.0, 1.0) as f32
        });
        let (color, rate) = tint(load, lines);
        let radius = half * (0.17 + 0.11 * pressure);
        scene.quads.push(Quad {
            x: cx,
            y: cy,
            half_w: radius,
            half_h: radius,
            color,
            shape: Shape::Orb,
            pulse: rate,
            arc: Arc::default(),
        });
        scene.labels.push(Label {
            x: cx,
            y: cy,
            text: format!("{read:.1}"),
            kind: "load",
        });
    }
    scene.animated = scene.runs > 0 || read.is_some();
    scene
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::tests::board;

    fn input(board: &Board) -> Input<'_> {
        Input {
            board,
            width: 1000.0,
            height: 800.0,
            now: board.as_of,
            offset_minutes: 0,
            seconds: 0.0,
            load: None,
        }
    }

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.001
    }

    #[test]
    fn 時刻の角は_分針と同じ() {
        let hour = 60 * MINUTE;
        assert!(near(angle(0, hour, 0), 0.0));
        assert!(near(angle(15 * MINUTE, hour, 0), TAU / 4.0));
        assert!(near(angle(hour + 45 * MINUTE, hour, 0), TAU * 0.75));
        // 時差が 1 時間の倍数なら、分の位置は同じ。30 分の時差なら、半周ずれる。
        assert!(near(angle(15 * MINUTE, hour, 540), TAU / 4.0));
        assert!(near(angle(15 * MINUTE, hour, 330), TAU * 0.75));
        // 1 周は線の値から（90 分なら、45 分が下）。
        assert!(near(angle(45 * MINUTE, 90 * MINUTE, 0), TAU / 2.0));
        assert!(near(angle(-15 * MINUTE, hour, 0), TAU * 0.75));
    }

    #[test]
    fn 軽い割り当ては輪を分け_重い割り当ては全てを占める() {
        // 重なる軽い 2 つは別の輪。後の軽い 1 つは、空いた外の輪へ戻る。
        let spans = [
            (0, 10, true),
            (5, 15, true),
            (10, 20, true),
            (20, 50, false),
        ];
        assert_eq!(assign(&spans, 2), [Some(0), Some(1), Some(0), None]);
        // 輪が足りなければ、外の輪に重ねる。
        assert_eq!(
            assign(&[(0, 10, true), (5, 15, true)], 1),
            [Some(0), Some(0)]
        );
    }

    #[test]
    fn load_の色と脈は_線の値で替わる() {
        let board = board();
        let lines = board.lines.ready();
        assert_eq!(tint(5.0, lines), (CALM, 1.2));
        assert_eq!(tint(20.0, lines).1, 2.4);
        assert_eq!(tint(20.0, lines).0, CALM);
        assert_eq!(tint(40.0, lines), (WARM, 4.0));
        assert_eq!(tint(50.0, lines), (HOT, 6.5));
        assert_eq!(tint(99.0, None), (CALM, 1.2));
    }

    #[test]
    fn 輪の絵は_割り当てと頼みと回と_load_を描く() {
        let board = board();
        let scene = ring(&input(&board));
        assert_eq!(
            (scene.tracks, scene.permits, scene.asks, scene.runs),
            (2, 2, 1, 1)
        );
        assert!(scene.animated);
        let arcs: Vec<&Quad> = scene
            .quads
            .iter()
            .filter(|q| q.shape == Shape::Arc && q.arc.sweep > 0.0 && q.arc.sweep < TAU)
            .collect();
        // 軽い割り当て（10〜30 分。今は 20 分）: 過ぎた分の薄い弧と、これからの弧。外の輪 1 本。
        let band = (OUTER - INNER) / 2.0;
        assert!(near(arcs[0].arc.from, TAU * 10.0 / 60.0) && near(arcs[0].arc.sweep, TAU / 6.0));
        assert!(arcs[0].color[3] < 0.5);
        assert!(near(arcs[1].arc.from, TAU * 20.0 / 60.0) && near(arcs[1].arc.sweep, TAU / 6.0));
        assert_eq!(arcs[1].color, LIGHT);
        assert!(
            near(arcs[1].arc.outer, OUTER - GAP) && near(arcs[1].arc.inner, OUTER - band + GAP)
        );
        // 重い割り当て（40〜70 分）: 全ての輪を占め、先の 45 分（65 分）で切る。
        assert_eq!(arcs[2].color, HEAVY);
        assert!(
            near(arcs[2].arc.from, TAU * 40.0 / 60.0) && near(arcs[2].arc.sweep, TAU * 25.0 / 60.0)
        );
        assert!(near(arcs[2].arc.inner, INNER + GAP) && near(arcs[2].arc.outer, OUTER - GAP));
        // 頼み（20 分）は、針からの点線。
        let dashed: Vec<&Quad> = scene
            .quads
            .iter()
            .filter(|q| q.shape == Shape::Dashed)
            .collect();
        assert_eq!(dashed.len(), 1);
        assert!(near(dashed[0].arc.from, TAU / 3.0) && near(dashed[0].arc.sweep, TAU / 3.0));
        // 字: 目盛り 4 つ・割り当ての Key 2 つ・頼みの Key 1 つ・load。
        let kinds = |kind| scene.labels.iter().filter(|l| l.kind == kind).count();
        assert_eq!(
            (kinds("tick"), kinds("key"), kinds("ask"), kinds("load")),
            (4, 2, 1, 1)
        );
        let load = scene.labels.iter().find(|l| l.kind == "load").unwrap();
        assert_eq!((load.text.as_str(), load.x, load.y), ("12.3", 500.0, 400.0));
        assert_eq!(scene.labels[1].text, "15");
    }

    #[test]
    fn 読めない節の物は描かず_線の値が無ければ輪は_1_本() {
        use resource_scheduler_view_core::section::Section;
        use resource_scheduler_view_core::text::Text;

        let mut board = board();
        let why = || Text::new("upstream-slow");
        board.lines = Section::Failed(why());
        board.permits = Section::Failed(why());
        board.asks = Section::Failed(why());
        board.runs = Section::Failed(why());
        board.state = Section::Failed(why());
        // 前に読めた load（寄せている途中の値）が残っていても、読めない時は描かない。
        let scene = ring(&Input {
            load: Some(12.0),
            ..input(&board)
        });
        assert_eq!(
            (scene.tracks, scene.permits, scene.asks, scene.runs),
            (1, 0, 0, 0)
        );
        assert!(!scene.animated);
        assert!(scene.quads.iter().all(|q| q.shape == Shape::Arc));
        assert!(scene.labels.iter().all(|l| l.kind == "tick"));
    }

    #[test]
    fn 過ぎた割り当ては薄い弧で_同じ物は_2_度描かない() {
        let mut board = board();
        let current = board.permits.ready().unwrap()[0].clone();
        let mut gone = current.clone();
        gone.id = None;
        gone.key = "member-z".into();
        gone.from = 2 * MINUTE;
        gone.until = 18 * MINUTE;
        gone.removed = Some(12 * MINUTE);
        if let resource_scheduler_view_core::section::Section::Ready(past) = &mut board.past {
            past.permits = vec![gone, current];
        }
        let scene = ring(&input(&board));
        assert_eq!(scene.permits, 3);
        // 窓の始まり（5 分）から、空けた時刻（12 分）まで。
        let first = scene
            .quads
            .iter()
            .find(|q| q.shape == Shape::Arc && q.arc.sweep > 0.0 && q.arc.sweep < TAU)
            .unwrap();
        assert!(near(first.arc.from, TAU * 5.0 / 60.0) && near(first.arc.sweep, TAU * 7.0 / 60.0));
        assert!(first.color[3] < 0.5);
    }
}
