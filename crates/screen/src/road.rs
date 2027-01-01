//! 奥行きの道（`/road`）の絵。ブラウザには触れない（native で試験する）。
//!
//! 先へ伸びる道を、手前から眺める。奥行きが時刻で、手前の門が今、奥ほど先。時がたつと、先の割り当てが門へ近づく。
//! 見える長さは、門の手前（過ぎた分）に少しと、先に割り当ての長さの上限（線の値 `maxMinutes`）の 1.5 倍。
//!
//! - **道の列**: 列の本数は、軽い割り当てを重ねてよい数（線の値 `lightMax`）。軽い割り当ては列 1 本の箱、重い割り当ては
//!   道の幅を全て占める背の高い箱。門を過ぎた分は、道に残る薄い跡。
//! - **門**: 今。門の上の字は、今の時刻。道を横切る淡い線は、時刻の目盛り（1 周の 1/4 ごと）。
//! - **頼み**: 道の右の肩の点線。門から、待っている順に、頼んだ長さずつ（位置は時刻でなく、待っている長さ）。
//! - **流れている回**: 門に浮かぶ粒。割り当ての内の回は、その箱の上、割り当ての外の回は、道の左の肩。
//! - **地平の光**: 1 分の load。線の値（`lightLoad`・`lightStopLoad`・`loadLimit`）で色と脈が替わる（時計の輪と同じ）。
//!
//! 目の向きは、絵を掴んで動かすと替わる（[`Eye`]）。字は、位置だけをここで決め、HTML で重ねる（[`Label`]）。
use resource_scheduler_view_core::board::Lines;

use crate::paint::{Arc, CALM, Color, HEAVY, LIGHT, Patch, Quad, Shape};
use crate::ring::{Input, Label, Scene, assign, period, tint};

const MINUTE: i64 = 60_000;

/// 目の高さ（道の幅の半分を 1 とした長さ。下の長さも同じ物差し）。目は、奥行き 0 の道の真ん中の上に在る。
const EYE_HEIGHT: f32 = 1.1;
/// 道の幅の半分。
const HALF: f32 = 1.0;
/// 門（今）の奥行きと、描く手前の端の奥行き。
const GATE: f32 = 2.4;
const CLIP: f32 = 1.0;
/// 割り当ての長さの上限 1 つぶんの奥行き。
const REACH: f32 = 14.0;
/// 先に見せる長さ（割り当ての長さの上限を 1 として）。
const AHEAD: f64 = 1.5;
/// 地平の高さ（canvas の高さを 1 として、上から）と、絵の広がり（canvas の高さを 1 とした、目から幕までの長さ）。
const HORIZON: f32 = 0.34;
const FOCAL: f32 = 0.9;
/// 箱の高さ（軽い・重い）と、門の高さ。
const LIGHT_BOX: f32 = 0.22;
const HEAVY_BOX: f32 = 0.36;
const GATE_HEIGHT: f32 = 0.62;
/// 列どうしの隙間の半分。
const GAP: f32 = 0.05;
/// 奥へ伸びる面を分ける数（遠くほど細くなる面の、光り方の歪みを抑える）。
const SEGMENTS: usize = 8;
/// 頼みの点線の、点と間を合わせた長さ（割り当ての長さの上限を 1 として）。
const DASH: f64 = 1.0 / 40.0;
/// Key の字を出す奥行きの上限（これより奥は、字が重なる）。
const LABEL_REACH: f32 = GATE + REACH * 0.8;

/// 割り当ての外の回の粒を、横に並べる数（越えたら、奥へ折り返す）と、折り返す段の上限（越えた粒は、最後の段に重ねる）。
const OUTSIDE_ACROSS: usize = 3;
const OUTSIDE_ROWS: usize = 4;

const WHITE: Color = [0.85, 0.92, 1.0, 1.0];

/// 目の向き（ラジアン）。`yaw` は右が正、`pitch` は上が正。0 なら、道の先をまっすぐ見る。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Eye {
    pub yaw: f32,
    pub pitch: f32,
}

impl Eye {
    /// 向きの限り（描く手前の端が、目の後ろへ回らない範囲）。
    pub const YAW_MAX: f32 = 0.35;
    pub const PITCH_MAX: f32 = 0.18;
    /// 掴んで動かした 1 px あたりの角。
    const TURN: f32 = 0.0025;

    /// 絵を掴んで `(dx, dy)` px 動かした後の向き（絵が指に付いて動く向き: 右へ動かすと、目は左を向く）。
    pub fn turned(self, dx: f32, dy: f32) -> Self {
        Self {
            yaw: (self.yaw - dx * Self::TURN).clamp(-Self::YAW_MAX, Self::YAW_MAX),
            pitch: (self.pitch + dy * Self::TURN).clamp(-Self::PITCH_MAX, Self::PITCH_MAX),
        }
    }
}

/// 見える時刻の窓（始まり・終わり）。
pub fn window(now: i64, lines: Option<&Lines>) -> (i64, i64) {
    let period = period(lines) as f64;
    (
        now - (period * f64::from((GATE - CLIP) / REACH)) as i64,
        now + (period * AHEAD) as i64,
    )
}

/// 時刻の奥行き（門が今。`period` は割り当ての長さの上限のミリ秒）。
pub fn depth(at: i64, now: i64, period: i64) -> f32 {
    GATE + ((at - now) as f64 / period.max(1) as f64) as f32 * REACH
}

/// 目。道の上の点（横・高さ・奥行き）を、canvas の位置にする。
#[derive(Clone, Copy, Debug)]
pub struct Camera {
    width: f32,
    height: f32,
    yaw: (f32, f32),
    pitch: (f32, f32),
}

impl Camera {
    pub fn new(width: f32, height: f32, eye: Eye) -> Self {
        Self {
            width,
            height,
            yaw: eye.yaw.sin_cos(),
            pitch: eye.pitch.sin_cos(),
        }
    }

    /// 点の canvas の位置（CSS の px）と、目からの奥行き。目の後ろの点は無い。
    pub fn project(&self, [x, y, z]: [f32; 3]) -> Option<(f32, f32, f32)> {
        let y = y - EYE_HEIGHT;
        // 目が右を向くと、物は左へ動く。上を向くと、物は下へ動く。
        let (x, z) = (
            x * self.yaw.1 - z * self.yaw.0,
            x * self.yaw.0 + z * self.yaw.1,
        );
        let (y, z) = (
            y * self.pitch.1 - z * self.pitch.0,
            y * self.pitch.0 + z * self.pitch.1,
        );
        let focal = self.height * FOCAL;
        (z > 0.05).then(|| {
            (
                self.width / 2.0 + focal * x / z,
                self.height * HORIZON - focal * y / z,
                z,
            )
        })
    }

    /// 道に平らな面（横 `x`・高さ `y`・奥行き `z` の範囲）。`along` なら、光り方の長い向きが奥行き（奥へ伸びる帯）で、
    /// 細かく分けて描く。違えば、長い向きは横（道を横切る線）。
    fn flat(
        &self,
        out: &mut Vec<Patch>,
        x: (f32, f32),
        y: f32,
        z: (f32, f32),
        look: Look,
        along: bool,
    ) {
        let (near, far) = (z.0.max(CLIP), z.1);
        if far <= near {
            return;
        }
        let steps = if along { SEGMENTS } else { 1 };
        // 手前ほど細かく分ける（奥行きの比で等しく）。
        let at = |n: usize| near * (far / near).powf(n as f32 / steps as f32);
        for n in 0..steps {
            let (a, b) = (at(n), at(n + 1));
            let part = |z: f32| (z - near) / (far - near) * 2.0 - 1.0;
            let inside = if along {
                [
                    [part(b), -1.0],
                    [part(b), 1.0],
                    [part(a), 1.0],
                    [part(a), -1.0],
                ]
            } else {
                [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]]
            };
            self.patch(
                out,
                [[x.0, y, b], [x.1, y, b], [x.1, y, a], [x.0, y, a]],
                inside,
                look,
            );
        }
    }

    /// 目に向いた立った面（横 `x`・高さ `y` の範囲。奥行き `z`）。`tall` なら、光り方の長い向きが高さ（柱）。
    fn wall(
        &self,
        out: &mut Vec<Patch>,
        x: (f32, f32),
        y: (f32, f32),
        z: f32,
        look: Look,
        tall: bool,
    ) {
        let inside = if tall {
            [[1.0, -1.0], [1.0, 1.0], [-1.0, 1.0], [-1.0, -1.0]]
        } else {
            [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]]
        };
        let z = z.max(CLIP);
        self.patch(
            out,
            [[x.0, y.1, z], [x.1, y.1, z], [x.1, y.0, z], [x.0, y.0, z]],
            inside,
            look,
        );
    }

    fn patch(
        &self,
        out: &mut Vec<Patch>,
        points: [[f32; 3]; 4],
        inside: [[f32; 2]; 4],
        look: Look,
    ) {
        let mut corners = [[0.0; 2]; 4];
        for (corner, point) in corners.iter_mut().zip(points) {
            let Some((x, y, _)) = self.project(point) else {
                return;
            };
            *corner = [x, y];
        }
        out.push(Patch {
            corners,
            inside,
            color: look.0,
            shape: look.1,
            pulse: 0.0,
        });
    }
}

/// 面の色と光り方。
type Look = (Color, Shape);

/// 奥行きの道の絵を作る。
pub fn road(input: &Input, eye: Eye) -> Scene {
    let board = input.board;
    let lines = board.lines.ready();
    let tracks = lines.map_or(1, |l| l.light_max.max(1) as usize);
    let (width, height) = (input.width, input.height);
    let now = input.now;
    let period = period(lines);
    let window = window(now, lines);
    let z = |at: i64| depth(at, now, period);
    let far = z(window.1);
    let camera = Camera::new(width, height, eye);
    let faded = |color: Color, alpha: f32| [color[0], color[1], color[2], alpha];
    let mut scene = Scene {
        tracks,
        ..Scene::default()
    };
    let orb = |x: f32, y: f32, half: f32, color: Color, pulse: f32| Quad {
        x,
        y,
        half_w: half,
        half_h: half,
        color,
        shape: Shape::Orb,
        pulse,
        arc: Arc::default(),
    };

    // 地平の線と、地平の光（1 分の load）。読めた時だけ描く。
    let Some((vanish_x, horizon, _)) = camera.project([0.0, EYE_HEIGHT, 1.0e6]) else {
        return scene;
    };
    scene.quads.push(Quad {
        x: width / 2.0,
        y: horizon,
        half_w: width / 2.0,
        half_h: 1.0,
        color: faded(WHITE, 0.2),
        shape: Shape::Bar,
        pulse: 0.0,
        arc: Arc::default(),
    });
    let read = board.state.ready().and_then(|state| state.load1);
    if let Some(read) = read {
        let load = input.load.unwrap_or(read);
        let pressure = lines.map_or(0.0, |l| {
            (load / f64::from(l.load_limit.max(1))).clamp(0.0, 1.0) as f32
        });
        let (color, rate) = tint(load, lines);
        let pulse = if input.seconds > 0.0 { rate } else { 0.0 };
        let half = height * (0.10 + 0.08 * pressure);
        scene.quads.push(orb(vanish_x, horizon, half, color, pulse));
        scene.labels.push(Label {
            x: vanish_x,
            y: horizon - half - 4.0,
            text: format!("{read:.1}"),
            kind: "load",
        });
    }

    // 道の列の縁（両の端は明るく、間は淡く）。
    let lane = HALF * 2.0 / tracks as f32;
    for n in 0..=tracks {
        let x = -HALF + lane * n as f32;
        let alpha = if n == 0 || n == tracks { 0.55 } else { 0.28 };
        camera.flat(
            &mut scene.patches,
            (x - 0.012, x + 0.012),
            0.0,
            (CLIP, far),
            (faded(WHITE, alpha), Shape::Bar),
            true,
        );
    }

    // 時刻の目盛り（使う人の所の時刻で、割り当ての長さの上限の 1/4 ごと。60 分の上限なら 15 分ごと）。
    let clock = |at: i64| {
        let local = (at + i64::from(input.offset_minutes) * MINUTE).div_euclid(MINUTE);
        format!(
            "{:02}:{:02}",
            local.div_euclid(60).rem_euclid(24),
            local.rem_euclid(60)
        )
    };
    let step = (period / 4).max(MINUTE);
    let offset = i64::from(input.offset_minutes) * MINUTE;
    let mut tick = (now + offset).div_euclid(step) * step - offset + step;
    let mut above = f32::MAX;
    while tick <= window.1 {
        let at = z(tick);
        // 遠くの線も見えるように、太さは奥行きに合わせる。
        let thick = at * 0.006;
        camera.flat(
            &mut scene.patches,
            (-HALF, HALF),
            0.0,
            (at - thick, at + thick),
            (faded(WHITE, 0.3), Shape::Bar),
            false,
        );
        if let Some((x, y, _)) = camera.project([-HALF - 0.32, 0.0, at])
            && above - y >= 16.0
        {
            above = y;
            scene.labels.push(Label {
                x,
                y,
                text: clock(tick),
                kind: "tick",
            });
        }
        tick += step;
    }

    // 門（今）: 道を横切る明るい線・両の柱・上の梁。上の字は今の時刻。
    let post = HALF + 0.08;
    let bright = (faded(WHITE, 0.9), Shape::Bar);
    camera.flat(
        &mut scene.patches,
        (-post, post),
        0.0,
        (GATE - 0.03, GATE + 0.03),
        bright,
        false,
    );
    for side in [-post, post] {
        camera.wall(
            &mut scene.patches,
            (side - 0.025, side + 0.025),
            (0.0, GATE_HEIGHT),
            GATE,
            bright,
            true,
        );
    }
    camera.wall(
        &mut scene.patches,
        (-post, post),
        (GATE_HEIGHT - 0.025, GATE_HEIGHT + 0.025),
        GATE,
        bright,
        false,
    );
    if let Some((x, y, _)) = camera.project([0.0, GATE_HEIGHT + 0.12, GATE]) {
        scene.labels.push(Label {
            x,
            y,
            text: clock(now),
            kind: "tick",
        });
    }

    // 割り当て: 空けていない物と、過ぎた分（空けた・終わった物）。
    struct Span<'a> {
        id: Option<i64>,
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
            id: p.id,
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
            id: p.id,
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
    let gap = GAP.min(lane * 0.15);
    // 回の粒が浮かぶ所: 割り当ての番号 → （横の真ん中・箱の高さ）。
    let mut boxes: Vec<(i64, f32, f32)> = Vec::new();
    for (s, row) in spans.iter().zip(&rows) {
        let (from, until) = (s.from.max(window.0), s.until.min(window.1));
        if until <= from {
            continue;
        }
        scene.permits += 1;
        let (x, top, color) = match row {
            Some(row) => {
                let left = -HALF + lane * *row as f32;
                ((left + gap, left + lane - gap), LIGHT_BOX, LIGHT)
            }
            None => ((-HALF + gap, HALF - gap), HEAVY_BOX, HEAVY),
        };
        // 門を過ぎた分は、道に残る薄い跡。
        if from < now {
            camera.flat(
                &mut scene.patches,
                x,
                0.0,
                (z(from), z(until.min(now))),
                (faded(color, 0.22), Shape::Block),
                true,
            );
        }
        // これからの分は、箱（道の上の淡い影・上の面・手前の面）。
        if until > now {
            let (front, back) = (z(from.max(now)), z(until));
            camera.flat(
                &mut scene.patches,
                x,
                0.0,
                (front, back),
                (faded(color, 0.3), Shape::Block),
                true,
            );
            camera.flat(
                &mut scene.patches,
                x,
                top,
                (front, back),
                (color, Shape::Block),
                true,
            );
            camera.wall(
                &mut scene.patches,
                x,
                (0.0, top),
                front,
                (faded(color, 0.75), Shape::Block),
                false,
            );
            if front <= LABEL_REACH
                && let Some((x, y, _)) = camera.project([(x.0 + x.1) / 2.0, top + 0.1, front])
            {
                scene.labels.push(Label {
                    x,
                    y,
                    text: s.key.to_owned(),
                    kind: "key",
                });
            }
            if let Some(id) = s.id.filter(|_| from <= now) {
                boxes.push((id, (x.0 + x.1) / 2.0, top));
            }
        }
    }

    // 頼み: 道の右の肩の点線。門から、待っている順に、頼んだ長さずつ。
    let shoulder = (HALF + 0.16, HALF + 0.26);
    let dash = ((period as f64 * DASH) as i64).max(1);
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
        // 初めと終わりに小さい間を空けて、隣の頼みと分ける。
        let mut at = from;
        while at + dash / 2 <= until {
            camera.flat(
                &mut scene.patches,
                shoulder,
                0.0,
                (z(at + dash / 8), z(at + dash * 5 / 8)),
                (color, Shape::Block),
                false,
            );
            at += dash;
        }
        if let Some((x, y, _)) =
            camera.project([shoulder.1 + 0.3, 0.0, z(from + (until - from) / 3)])
        {
            scene.labels.push(Label {
                x,
                y,
                text: ask.key.clone(),
                kind: "ask",
            });
        }
    }

    // 流れている回: 門に浮かぶ粒。割り当ての内の回は箱の上、外の回は道の左の肩（明滅は、動きを抑えない時だけ）。
    let running = board
        .runs
        .ready()
        .into_iter()
        .flatten()
        .filter(|run| run.ended.is_none());
    let mut outside = 0usize;
    for (n, run) in running.enumerate() {
        scene.runs += 1;
        let inside = run.permit.and_then(|id| boxes.iter().find(|b| b.0 == id));
        let (x, y, z, color) = match inside {
            Some(&(_, x, top)) => (x, top + 0.2, GATE, WHITE),
            // 道の左の肩に 3 つずつ並べ、多ければ奥へ折り返す（canvas の外へ出さない）。
            None => {
                let (across, row) = (
                    outside % OUTSIDE_ACROSS,
                    (outside / OUTSIDE_ACROSS).min(OUTSIDE_ROWS - 1),
                );
                outside += 1;
                (
                    -HALF - 0.21 - 0.16 * across as f32,
                    0.2,
                    GATE + 0.45 * row as f32,
                    CALM,
                )
            }
        };
        // ゆっくり上下に揺れる。
        let sway = (input.seconds * 1.6 + n as f64 * 1.3).sin() as f32 * 0.03;
        let lift = if input.seconds > 0.0 { sway } else { 0.0 };
        if let Some((x, y, depth)) = camera.project([x, y + lift, z]) {
            let pulse = if input.seconds > 0.0 { 3.0 } else { 0.0 };
            scene
                .quads
                .push(orb(x, y, height * FOCAL * 0.07 / depth, color, pulse));
        }
    }

    scene.animated = scene.runs > 0 || read.is_some();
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
    fn 奥行きは時刻で_門が今() {
        let hour = 60 * MINUTE;
        assert!(near(depth(0, 0, hour), GATE));
        assert!(near(depth(hour, 0, hour), GATE + REACH));
        assert!(near(depth(30 * MINUTE, 0, hour), GATE + REACH / 2.0));
        // 窓は、描く手前の端から、上限の 1.5 倍の先まで。
        let window = window(0, None);
        assert!(near(depth(window.0, 0, hour), CLIP));
        assert_eq!(window.1, 90 * MINUTE);
    }

    #[test]
    fn 遠い物ほど地平へ寄り_小さくなる() {
        let camera = Camera::new(1000.0, 800.0, Eye::default());
        let at = |x: f32, z: f32| camera.project([x, 0.0, z]).unwrap();
        // 道の真ん中は、canvas の真ん中の縦の線の上。
        assert!(near(at(0.0, GATE).0, 500.0));
        // 道の上の点は地平より下で、遠いほど地平（高さの 0.34）へ寄る。
        let horizon = 800.0 * HORIZON;
        assert!(at(0.0, GATE).1 > at(0.0, 10.0).1 && at(0.0, 10.0).1 > horizon);
        assert!(near(at(0.0, 1.0e6).1, horizon));
        // 道の幅は、奥行きに反比例して狭まる。
        let wide = |z: f32| at(HALF, z).0 - at(-HALF, z).0;
        assert!(near(wide(4.0), wide(8.0) * 2.0));
        // 目の後ろの点は無い。
        assert_eq!(camera.project([0.0, 0.0, -1.0]), None);
    }

    #[test]
    fn 目の向きは_掴んだ向きへ絵が動き_限りで止まる() {
        let eye = Eye::default().turned(40.0, 20.0);
        assert!(eye.yaw < 0.0 && eye.pitch > 0.0);
        let (straight, turned) = (
            Camera::new(1000.0, 800.0, Eye::default()),
            Camera::new(1000.0, 800.0, eye),
        );
        let point = [0.0, 0.0, 6.0];
        let (a, b) = (
            straight.project(point).unwrap(),
            turned.project(point).unwrap(),
        );
        // 右下へ掴んで動かすと、絵も右下へ動く。
        assert!(b.0 > a.0 && b.1 > a.1);
        let most = Eye::default().turned(-1.0e6, -1.0e6);
        assert_eq!((most.yaw, most.pitch), (Eye::YAW_MAX, -Eye::PITCH_MAX));
        // 限りまで向いても、描く手前の端の角は目の前に在る。
        for eye in [most, Eye::default().turned(1.0e6, 1.0e6)] {
            let camera = Camera::new(1000.0, 800.0, eye);
            for x in [-HALF - 0.6, HALF + 0.6] {
                assert!(camera.project([x, 0.0, CLIP]).is_some());
            }
        }
    }

    #[test]
    fn 道の絵は_割り当てと頼みと回と_load_を描く() {
        let board = board();
        let scene = road(&input(&board), Eye::default());
        assert_eq!(
            (scene.tracks, scene.permits, scene.asks, scene.runs),
            (2, 2, 1, 1)
        );
        // 流れている回が在るので、動く。ただし、動きを抑える時（秒が 0）は明滅させない。
        assert!(scene.animated);
        assert!(scene.quads.iter().all(|q| q.pulse == 0.0));
        // 軽い割り当て（今も続く）の箱の上の面は、軽い色。重い割り当て（先）の箱は、重い色で、より奥（上）に在る。
        let tops = |color: Color| -> Vec<&Patch> {
            scene
                .patches
                .iter()
                .filter(|p| p.shape == Shape::Block && p.color == color)
                .collect()
        };
        let (light, heavy) = (tops(LIGHT), tops(HEAVY));
        assert_eq!((light.len(), heavy.len()), (SEGMENTS, SEGMENTS));
        let lowest = |patches: &[&Patch]| {
            patches
                .iter()
                .flat_map(|p| p.corners)
                .map(|c| c[1])
                .fold(f32::MIN, f32::max)
        };
        assert!(lowest(&heavy) < lowest(&light));
        // 軽い割り当ては左の列だけ（真ん中より左）、重い割り当ては道の両側に掛かる。
        assert!(light.iter().flat_map(|p| p.corners).all(|c| c[0] < 500.0));
        assert!(heavy.iter().flat_map(|p| p.corners).any(|c| c[0] < 500.0));
        assert!(heavy.iter().flat_map(|p| p.corners).any(|c| c[0] > 500.0));
        // 字: 割り当ての Key 2 つ・頼みの Key 1 つ・load 1 つ。目盛りは、門の上の今の時刻と、先の 15 分ごと。
        let kinds = |kind: &str| scene.labels.iter().filter(|l| l.kind == kind).count();
        assert_eq!((kinds("key"), kinds("ask"), kinds("load")), (2, 1, 1));
        let ticks: Vec<_> = scene
            .labels
            .iter()
            .filter(|l| l.kind == "tick")
            .map(|l| l.text.as_str())
            .collect();
        assert!(ticks.starts_with(&["00:30", "00:45"]) && ticks.contains(&"00:20"));
        // 回の粒は、門の奥行きに浮かぶ（地平より下）。
        let orbs: Vec<_> = scene
            .quads
            .iter()
            .filter(|q| q.shape == Shape::Orb)
            .collect();
        assert_eq!(orbs.len(), 2);
        assert!(orbs[1].y > 800.0 * HORIZON);
    }

    #[test]
    fn 読めない節の物は描かず_線の値が無ければ列は_1_本() {
        let mut board = board();
        let why = || Text::new("upstream-slow");
        board.lines = Section::Failed(why());
        board.permits = Section::Failed(why());
        board.asks = Section::Failed(why());
        board.runs = Section::Failed(why());
        board.state = Section::Failed(why());
        board.past = Section::Failed(why());
        let scene = road(&input(&board), Eye::default());
        assert_eq!(
            (scene.tracks, scene.permits, scene.asks, scene.runs),
            (1, 0, 0, 0)
        );
        assert!(!scene.animated);
        // 残るのは、地平の線と、道の縁・目盛り・門。
        assert_eq!(scene.quads.len(), 1);
        assert!(scene.patches.iter().all(|p| p.shape == Shape::Bar));
        assert!(scene.labels.iter().all(|l| l.kind == "tick"));
    }

    #[test]
    fn 割り当ての外の回が多くても_粒は道の左の肩から離れない() {
        let mut board = board();
        if let Section::Ready(runs) = &mut board.runs {
            let mut run = runs[0].clone();
            run.permit = None;
            *runs = (0..40)
                .map(|n| {
                    let mut run = run.clone();
                    run.id = format!("run-{n}");
                    run
                })
                .collect();
        }
        board.state = Section::Failed(Text::new("upstream-slow"));
        let scene = road(&input(&board), Eye::default());
        assert_eq!(scene.runs, 40);
        let orbs: Vec<_> = scene
            .quads
            .iter()
            .filter(|q| q.shape == Shape::Orb)
            .collect();
        assert_eq!(orbs.len(), 40);
        // 全ての粒が、canvas の内の、道の真ん中より左に在る。
        assert!(orbs.iter().all(|q| q.x > 0.0 && q.x < 500.0));
    }

    #[test]
    fn 門を過ぎた分は薄い跡で_箱にしない() {
        let mut board = board();
        // 全ての割り当てを、今より前に終わらせる。
        let now = board.as_of;
        if let Section::Ready(permits) = &mut board.permits {
            for (n, permit) in permits.iter_mut().enumerate() {
                permit.from = now - (3 - n as i64) * MINUTE;
                permit.until = now - MINUTE / 2;
            }
        }
        // 頼みの点線も同じ色の面なので、ここでは外す。
        board.asks = Section::Ready(vec![]);
        let scene = road(&input(&board), Eye::default());
        assert_eq!(scene.permits, 2);
        let blocks: Vec<_> = scene
            .patches
            .iter()
            .filter(|p| {
                p.shape == Shape::Block
                    && (p.color[..3] == LIGHT[..3] || p.color[..3] == HEAVY[..3])
            })
            .collect();
        assert!(!blocks.is_empty() && blocks.iter().all(|p| p.color[3] == 0.22));
        assert_eq!(scene.labels.iter().filter(|l| l.kind == "key").count(), 0);
    }
}
