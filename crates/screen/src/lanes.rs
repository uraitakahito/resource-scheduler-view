//! 時間の帯（`/lanes`）の絵。ブラウザには触れない（native で試験する）。
//!
//! 横が時刻の時間割。左が過ぎた分、右が先で、縦の明るい線が今。見える幅は、割り当ての長さの上限（線の値 `maxMinutes`）の
//! 2 倍（今の後ろに半分、先に 1.5 倍。60 分なら、30 分前から 90 分先まで）。上から順に:
//!
//! - **割り当ての列**: 列の本数は、軽い割り当てを重ねてよい数（線の値 `lightMax`）。軽い割り当ては列 1 本の帯、重い割り当ては
//!   全ての列を占める帯。過ぎた分（今より左と、空けた・終わった割り当て）は薄い。
//! - **頼み**: 点線。今の線から、待っている順に、頼んだ長さずつ（位置は時刻でなく、待っている長さ）。
//! - **回**: 細い帯。始まりから終わり（流れている回は今）まで。流れている回は、頭に明滅する粒が付く。
//! - **load**: 読んだ点の並びと、線の値（`lightLoad`・`lightStopLoad`・`loadLimit`）の横線。
//!
//! 字（時刻の目盛り・Key・線の値）は、位置だけをここで決め、HTML で重ねる（[`Label`]）。
use resource_scheduler_view_core::board::{Lines, PAST_WINDOW_MILLIS};

use crate::paint::{Arc, CALM, Color, HEAVY, HOT, LIGHT, Quad, Shape};
use crate::ring::{Input, Label, Scene, WARM, assign, period, tint};

const MINUTE: i64 = 60_000;

/// 今の後ろと先に見せる長さ（割り当ての長さの上限を 1 として）。後ろは、過ぎた分を持つ長さ（[`PAST_WINDOW_MILLIS`]）まで。
const BEHIND: f64 = 0.5;
const AHEAD: f64 = 1.5;

/// 時刻の軸の左と右（canvas の幅を 1 として）。
const LEFT: f32 = 0.06;
const RIGHT: f32 = 0.97;
/// 上からの位置（canvas の高さを 1 として）。
const TICK_LABEL: f32 = 0.06;
const TOP: f32 = 0.10;
const BOTTOM: f32 = 0.95;
const LANES_TOP: f32 = 0.13;
const LANES_BOTTOM: f32 = 0.45;
const ASKS: f32 = 0.505;
const ASK_LABEL: f32 = 0.54;
const RUNS_TOP: f32 = 0.60;
const RUN_ROW: f32 = 0.028;
const RUN_ROWS: usize = 4;
const LOAD_TOP: f32 = 0.75;
const LOAD_BOTTOM: f32 = 0.93;
/// 列どうしの隙間の半分。
const GAP: f32 = 0.012;
/// 頼みの点線の、点と間を合わせた長さ（px）。
const DASH: f32 = 12.0;

const WHITE: Color = [0.85, 0.92, 1.0, 1.0];

/// 見える時刻の窓（始まり・終わり）。
pub fn window(now: i64, lines: Option<&Lines>) -> (i64, i64) {
    let period = period(lines) as f64;
    (
        now - ((period * BEHIND) as i64).min(PAST_WINDOW_MILLIS),
        now + (period * AHEAD) as i64,
    )
}

/// 時刻の横の位置（px）。窓の始まりが軸の左、終わりが右。
pub fn across(at: i64, window: (i64, i64), width: f32) -> f32 {
    let t = (at - window.0) as f64 / (window.1 - window.0).max(1) as f64;
    width * (LEFT + (RIGHT - LEFT) * t as f32)
}

/// 時間の帯の絵を作る。
pub fn lanes(input: &Input) -> Scene {
    let board = input.board;
    let lines = board.lines.ready();
    let tracks = lines.map_or(1, |l| l.light_max.max(1) as usize);
    let (width, height) = (input.width, input.height);
    let now = input.now;
    let window = window(now, lines);
    let x = |at: i64| across(at, window, width);
    let faded = |color: Color, alpha: f32| [color[0], color[1], color[2], alpha];
    // 横の帯（時刻の始まりと終わり・縦の真ん中・半分の太さ）。
    let bar = |from: i64, until: i64, y: f32, half_h: f32, color: Color| {
        let (x0, x1) = (x(from), x(until));
        Quad {
            x: (x0 + x1) / 2.0,
            y,
            half_w: (x1 - x0) / 2.0,
            half_h,
            color,
            shape: Shape::Bar,
            pulse: 0.0,
            arc: Arc::default(),
        }
    };
    // 縦の線。
    let upright = |at: i64, top: f32, bottom: f32, half_w: f32, color: Color| Quad {
        x: x(at),
        y: height * (top + bottom) / 2.0,
        half_w,
        half_h: height * (bottom - top) / 2.0,
        color,
        shape: Shape::Bar,
        pulse: 0.0,
        arc: Arc::default(),
    };
    let mut scene = Scene {
        tracks,
        ..Scene::default()
    };

    // 時刻の目盛り（使う人の所の時刻で、窓の 1/8 ごと。60 分の上限なら 15 分ごと）。
    let step = ((window.1 - window.0) / 8).max(MINUTE);
    let offset = i64::from(input.offset_minutes) * MINUTE;
    let mut tick = (window.0 + offset).div_euclid(step) * step - offset;
    while tick <= window.1 {
        if tick >= window.0 {
            scene
                .quads
                .push(upright(tick, TOP, BOTTOM, 0.75, faded(WHITE, 0.16)));
            let local = (tick + offset).div_euclid(MINUTE);
            scene.labels.push(Label {
                x: x(tick),
                y: height * TICK_LABEL,
                text: format!(
                    "{:02}:{:02}",
                    local.div_euclid(60).rem_euclid(24),
                    local.rem_euclid(60)
                ),
                kind: "tick",
            });
        }
        tick += step;
    }

    // 列の縁の淡い線。
    let band = (LANES_BOTTOM - LANES_TOP) / tracks as f32;
    for n in 0..=tracks {
        let y = height * (LANES_TOP + band * n as f32);
        scene
            .quads
            .push(bar(window.0, window.1, y, 0.75, faded(WHITE, 0.14)));
    }

    // 割り当て: 空けていない物と、過ぎた分（空けた・終わった物）。
    struct Span<'a> {
        from: i64,
        until: i64,
        light: bool,
        key: &'a str,
    }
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
        })
        .collect();
    spans.extend(past);
    spans.sort_by_key(|s| s.from);
    let rows = assign(
        &spans
            .iter()
            .map(|s| (s.from, s.until, s.light))
            .collect::<Vec<_>>(),
        tracks,
    );
    let gap = GAP.min(band * 0.15);
    for (s, row) in spans.iter().zip(&rows) {
        let (from, until) = (s.from.max(window.0), s.until.min(window.1));
        if until <= from {
            continue;
        }
        scene.permits += 1;
        let (y, half_h, color) = match row {
            Some(row) => (
                LANES_TOP + band * (*row as f32 + 0.5),
                band / 2.0 - gap,
                LIGHT,
            ),
            None => (
                (LANES_TOP + LANES_BOTTOM) / 2.0,
                (LANES_BOTTOM - LANES_TOP) / 2.0 - gap,
                HEAVY,
            ),
        };
        let (y, half_h) = (height * y, height * half_h);
        // 過ぎた分は薄く、これからの分は明るく。
        if from < now {
            scene.quads.push(Quad {
                shape: Shape::Block,
                ..bar(from, until.min(now), y, half_h, faded(color, 0.22))
            });
        }
        if until > now {
            scene.quads.push(Quad {
                shape: Shape::Block,
                ..bar(from.max(now), until, y, half_h, color)
            });
        }
        let middle = if until > now {
            (from.max(now) + until) / 2
        } else {
            (from + until) / 2
        };
        scene.labels.push(Label {
            x: x(middle),
            y,
            text: s.key.to_owned(),
            kind: "key",
        });
    }

    // 頼み: 点線。今の線から、待っている順に、頼んだ長さずつ。
    let mut cursor = now;
    for ask in board.asks.ready().into_iter().flatten() {
        let from = cursor;
        cursor += i64::from(ask.minutes) * MINUTE;
        let until = cursor.min(window.1);
        if until <= from {
            continue;
        }
        scene.asks += 1;
        let color = faded(if ask.light { LIGHT } else { HEAVY }, 0.8);
        let (x0, x1) = (x(from), x(until));
        let mut at = x0;
        // 初めと終わりに小さい間を空けて、隣の頼みと分ける。
        while at + DASH * 0.5 <= x1 {
            scene.quads.push(Quad {
                x: at + DASH * 0.3,
                y: height * ASKS,
                half_w: DASH * 0.25,
                half_h: height * 0.012,
                color,
                shape: Shape::Bar,
                pulse: 0.0,
                arc: Arc::default(),
            });
            at += DASH;
        }
        scene.labels.push(Label {
            x: (x0 + x1) / 2.0,
            y: height * ASK_LABEL,
            text: ask.key.clone(),
            kind: "ask",
        });
    }

    // 回: 流れている回と、終わった回。始まりの順に、空いている段へ。
    // 流れているかは、流れている回の節に在るかで決める。過ぎた分にだけ在る、終わりの無い回（終わりの知らせが無い物）は、
    // 薄い帯だけにする。流れている回の節が読めない時は、その回も描かない。
    let current = board.runs.ready();
    let mut runs: Vec<_> = current
        .into_iter()
        .flatten()
        .map(|run| (run, run.ended.is_none()))
        .collect();
    let ended: Vec<_> = board
        .past
        .ready()
        .into_iter()
        .flat_map(|past| &past.runs)
        .filter(|run| !runs.iter().any(|(r, _)| r.id == run.id))
        .filter(|run| run.ended.is_some() || current.is_some())
        .map(|run| (run, false))
        .collect();
    runs.extend(ended);
    runs.sort_by_key(|(run, _)| run.at);
    let mut busy_until = [i64::MIN; RUN_ROWS];
    for (run, running) in runs {
        let end = run.ended.unwrap_or(now).max(run.at);
        let (from, until) = (run.at.max(window.0), end.min(window.1));
        if until < from || end < window.0 {
            continue;
        }
        scene.runs += 1;
        let row = busy_until
            .iter()
            .position(|&busy| busy <= run.at)
            .unwrap_or(RUN_ROWS - 1);
        busy_until[row] = busy_until[row].max(end);
        let y = height * (RUNS_TOP + RUN_ROW * row as f32);
        let color = match (run.permit.is_some(), run.light) {
            (true, true) => LIGHT,
            (true, false) => HEAVY,
            (false, _) => CALM,
        };
        scene.quads.push(bar(
            from,
            until,
            y,
            height * 0.006,
            faded(color, if running { 0.9 } else { 0.35 }),
        ));
        if running {
            let radius = height * 0.016;
            scene.quads.push(Quad {
                x: x(until),
                y,
                half_w: radius,
                half_h: radius,
                color,
                shape: Shape::Orb,
                pulse: if input.seconds > 0.0 { 3.0 } else { 0.0 },
                arc: Arc::default(),
            });
            scene.animated = true;
        }
    }

    // load: 読んだ点の並びと、線の値の横線。
    let points: Vec<_> = board
        .load
        .iter()
        .filter(|p| p.at >= window.0 && p.at <= now)
        .collect();
    let peak = points.iter().map(|p| p.load1).fold(0.0, f64::max);
    let top = lines
        .map_or(peak, |l| peak.max(f64::from(l.load_limit) * 1.1))
        .max(1.0);
    let level = |load: f64| {
        height * (LOAD_BOTTOM - (LOAD_BOTTOM - LOAD_TOP) * (load / top).clamp(0.0, 1.0) as f32)
    };
    scene.quads.push(bar(
        window.0,
        window.1,
        level(0.0),
        0.75,
        faded(WHITE, 0.14),
    ));
    if let Some(lines) = lines {
        for (value, color) in [
            (lines.light_load, CALM),
            (lines.light_stop_load, WARM),
            (lines.load_limit, HOT),
        ] {
            let y = level(f64::from(value));
            scene
                .quads
                .push(bar(window.0, window.1, y, 0.75, faded(color, 0.45)));
            scene.labels.push(Label {
                x: width * LEFT * 0.5,
                y,
                text: value.to_string(),
                kind: "tick",
            });
        }
    }
    let radius = height * 0.008;
    for point in points {
        let (color, _) = tint(point.load1, lines);
        scene.quads.push(Quad {
            x: x(point.at),
            y: level(point.load1),
            half_w: radius,
            half_h: radius,
            color,
            shape: Shape::Orb,
            pulse: 0.0,
            arc: Arc::default(),
        });
    }

    // 今の線。
    scene
        .quads
        .push(upright(now, TOP, BOTTOM, 1.5, faded(WHITE, 0.9)));
    scene
}

#[cfg(test)]
mod tests {
    use resource_scheduler_view_core::board::Board;
    use resource_scheduler_view_core::section::Section;
    use resource_scheduler_view_core::text::Text;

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
        (a - b).abs() < 0.01
    }

    #[test]
    fn 窓は上限の_2_倍で_今は左から_4_分の_1() {
        let board = board();
        let now = board.as_of;
        let window = window(now, board.lines.ready());
        assert_eq!(window, (now - 30 * MINUTE, now + 90 * MINUTE));
        assert!(near(across(window.0, window, 1000.0), 1000.0 * LEFT));
        assert!(near(across(window.1, window, 1000.0), 1000.0 * RIGHT));
        assert!(near(
            across(now, window, 1000.0),
            1000.0 * (LEFT + (RIGHT - LEFT) * 0.25)
        ));
        // 線の値が読めなければ、上限は 60 分と見る。
        assert_eq!(super::window(0, None), (-30 * MINUTE, 90 * MINUTE));
    }

    #[test]
    fn 帯の絵は_割り当てと頼みと回と_load_を描く() {
        let board = board();
        let scene = lanes(&input(&board));
        let window = window(board.as_of, board.lines.ready());
        let x = |minutes: i64| across(minutes * MINUTE, window, 1000.0);
        assert_eq!(
            (scene.tracks, scene.permits, scene.asks, scene.runs),
            (2, 2, 1, 1)
        );
        // 流れている回が在るので、動く。ただし、動きを抑える時（秒が 0）は明滅させない。
        assert!(scene.animated);
        assert!(scene.quads.iter().all(|q| q.pulse == 0.0));
        let bars: Vec<_> = scene
            .quads
            .iter()
            .filter(|q| q.shape == Shape::Block && (q.color == LIGHT || q.color == HEAVY))
            .collect();
        // 軽い割り当て（10〜30 分。今は 20 分）の、これからの分: 今から 30 分まで、上の列。
        let band = (LANES_BOTTOM - LANES_TOP) / 2.0;
        assert!(near(bars[0].x - bars[0].half_w, x(20)) && near(bars[0].x + bars[0].half_w, x(30)));
        assert!(near(bars[0].y, 800.0 * (LANES_TOP + band * 0.5)));
        assert!(near(bars[0].half_h, 800.0 * (band / 2.0 - GAP)));
        // 重い割り当て（40〜70 分）は、全ての列を占める。
        assert!(near(bars[1].x - bars[1].half_w, x(40)) && near(bars[1].x + bars[1].half_w, x(70)));
        assert!(near(bars[1].y, 800.0 * (LANES_TOP + LANES_BOTTOM) / 2.0));
        assert!(near(
            bars[1].half_h,
            800.0 * ((LANES_BOTTOM - LANES_TOP) / 2.0 - GAP)
        ));
        // 字: 時刻の目盛り 8 つ（15 分ごと。窓は 23:50 から 01:50）と線の値 3 つ・割り当ての Key 2 つ・頼みの Key 1 つ。
        let kinds = |kind: &str| scene.labels.iter().filter(|l| l.kind == kind).count();
        assert_eq!((kinds("tick"), kinds("key"), kinds("ask")), (11, 2, 1));
        let texts: Vec<_> = scene.labels.iter().map(|l| l.text.as_str()).collect();
        assert!(texts.starts_with(&["00:00", "00:15", "00:30"]));
        assert!(["20", "40", "50"].iter().all(|line| texts.contains(line)));
        // 時差（+9 時間）は、目盛りの字に出る。
        let scene = lanes(&Input {
            offset_minutes: 540,
            ..input(&board)
        });
        assert_eq!(scene.labels[0].text, "09:00");
    }

    #[test]
    fn 読めない節の物は描かず_線の値が無ければ列は_1_本() {
        let mut board = board();
        let why = || Text::new("upstream-slow");
        board.lines = Section::Failed(why());
        board.permits = Section::Failed(why());
        board.asks = Section::Failed(why());
        board.runs = Section::Failed(why());
        board.past = Section::Failed(why());
        board.load.clear();
        let scene = lanes(&input(&board));
        assert_eq!(
            (scene.tracks, scene.permits, scene.asks, scene.runs),
            (1, 0, 0, 0)
        );
        assert!(!scene.animated);
        assert!(scene.quads.iter().all(|q| q.shape == Shape::Bar));
        assert!(scene.labels.iter().all(|l| l.kind == "tick"));
    }

    #[test]
    fn 過ぎた分にだけ在る_終わりの無い回は_流れている回にしない() {
        let mut board = board();
        let lost = match (&board.runs, &mut board.past) {
            (Section::Ready(runs), Section::Ready(past)) => {
                let mut run = runs[0].clone();
                run.id = "run-lost".into();
                past.runs.push(run.clone());
                run
            }
            _ => unreachable!(),
        };
        assert!(lost.ended.is_none());
        // 流れている回 1 つに粒 1 つ。過ぎた分の回は、帯だけ。
        let scene = lanes(&input(&board));
        assert_eq!(scene.runs, 2);
        let orbs = |scene: &Scene| scene.quads.iter().filter(|q| q.shape == Shape::Orb).count();
        assert_eq!(orbs(&scene), 1 + board.load.len());
        // 流れている回の節が読めない時は、過ぎた分の終わりの無い回も描かない。
        board.runs = Section::Failed(Text::new("upstream-slow"));
        let scene = lanes(&input(&board));
        assert_eq!((scene.runs, scene.animated), (0, false));
        assert_eq!(orbs(&scene), board.load.len());
    }

    #[test]
    fn 窓の外の物は描かず_掛かる物は窓で切る() {
        let mut board = board();
        if let Section::Ready(permits) = &mut board.permits {
            // 今は 20 分。窓は -10 分から 110 分。
            permits[0].from = -40 * MINUTE;
            permits[0].until = -20 * MINUTE;
            permits[1].from = 100 * MINUTE;
            permits[1].until = 160 * MINUTE;
        }
        let scene = lanes(&input(&board));
        assert_eq!(scene.permits, 1);
        let heavy = scene
            .quads
            .iter()
            .find(|q| q.color == HEAVY)
            .expect("重い割り当ての帯");
        assert!(near(heavy.x + heavy.half_w, 1000.0 * RIGHT));
    }
}
