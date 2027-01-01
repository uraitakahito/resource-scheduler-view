//! GPU で描く物の一覧。絵は、光る四角（[`Quad`]）を足し算で重ねて作る。ブラウザには触れない（native で試験する）。
//!
//! 位置は canvas の CSS の px（左上が原点、下へ y が増える）。頂点の並びは [`FLOATS`]（`glow.vert` の location の順）。
//!
//! 時間の帯の絵は、まだ下地（[`base`]）だけ（時計の輪は `ring.rs`）: 真ん中に load の光（線に近いほど大きく、赤へ寄る）、その下に今の割り当ての
//! 四角（軽い割り当ては細く、重い割り当ては太い）。見方ごとの絵は、この部品で後から描く。
use resource_scheduler_view_core::board::Board;

/// 頂点 1 つの数の数: 位置 2・四角の中の位置 2・色 4・形と明滅 2・弧 4。
pub const FLOATS: usize = 14;

/// 地の色（暗い青）。
pub const NIGHT: [f32; 3] = [0.035, 0.045, 0.075];

/// 色（RGBA）。
pub type Color = [f32; 4];

/// 静かな時の光（青緑）と、線まで来た時の光（赤）。
pub const CALM: Color = [0.25, 0.85, 0.80, 1.0];
pub const HOT: Color = [1.0, 0.30, 0.22, 1.0];
/// 軽い割り当てと、重い割り当て。
pub const LIGHT: Color = [0.45, 0.75, 1.0, 1.0];
pub const HEAVY: Color = [1.0, 0.72, 0.30, 1.0];

/// 四角の中の光り方。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// 帯: 太さの向きの真ん中ほど明るい。
    Bar,
    /// 丸い光: 真ん中ほど明るい。
    Orb,
    /// 弧: 四角の真ん中を中心にした輪の一部（[`Quad::arc`]）。幅 0 の弧は、中心から外へ向く線（針）になる。
    Arc,
    /// 点線の弧。
    Dashed,
}

/// 弧の形。角は、上（12 時）が 0 で時計回りのラジアン。半径は、四角の半分の幅を 1 とした比。
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Arc {
    /// 始まりの角（0 以上 2π 未満）。
    pub from: f32,
    /// 始まりから時計回りに進む角（0 以上 2π 以下）。
    pub sweep: f32,
    pub inner: f32,
    pub outer: f32,
}

/// 光る四角 1 つ（真ん中と、半分の幅・高さ）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quad {
    pub x: f32,
    pub y: f32,
    pub half_w: f32,
    pub half_h: f32,
    pub color: Color,
    pub shape: Shape,
    /// 明滅の速さ（ラジアン毎秒。0 なら明滅しない）。
    pub pulse: f32,
    /// 弧の形（[`Shape::Arc`]・[`Shape::Dashed`] の時だけ読む）。
    pub arc: Arc,
}

/// 2 つの色の間（`t` は 0 から 1）。
pub fn mix(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    // 両端（0 と 1）で、元の色とちょうど同じになる形。
    std::array::from_fn(|i| a[i] * (1.0 - t) + b[i] * t)
}

/// 四角の並びを、頂点の数の並びにする（四角 1 つが三角 2 つ・頂点 6 つ）。
pub fn floats(quads: &[Quad]) -> Vec<f32> {
    const CORNERS: [(f32, f32); 6] = [
        (-1.0, -1.0),
        (1.0, -1.0),
        (1.0, 1.0),
        (-1.0, -1.0),
        (1.0, 1.0),
        (-1.0, 1.0),
    ];
    let mut out = Vec::with_capacity(quads.len() * 6 * FLOATS);
    for q in quads {
        let shape = match q.shape {
            Shape::Bar => 0.0,
            Shape::Orb => 1.0,
            Shape::Arc => 2.0,
            Shape::Dashed => 3.0,
        };
        for (u, v) in CORNERS {
            out.extend([q.x + u * q.half_w, q.y + v * q.half_h, u, v]);
            out.extend(q.color);
            out.extend([shape, q.pulse]);
            out.extend([q.arc.from, q.arc.sweep, q.arc.inner, q.arc.outer]);
        }
    }
    out
}

/// どの見方にも使う下地。`width`・`height` は canvas の CSS の大きさ。
pub fn base(board: &Board, width: f32, height: f32) -> Vec<Quad> {
    let mut quads = Vec::new();
    let (cx, cy) = (width / 2.0, height * 0.42);
    let unit = width.min(height);
    // load の光。線の値が読めなければ、静かな色の小さい光。
    let pressure = match (board.state.ready(), board.lines.ready()) {
        (Some(state), Some(lines)) => state.pressure(lines.load_limit),
        _ => 0.0,
    };
    if board.state.ready().is_some_and(|s| s.load1.is_some()) {
        let radius = unit * (0.12 + 0.20 * pressure);
        quads.push(Quad {
            x: cx,
            y: cy,
            half_w: radius,
            half_h: radius,
            color: mix(CALM, HOT, pressure),
            shape: Shape::Orb,
            pulse: 0.0,
            arc: Arc::default(),
        });
    }
    // 今の割り当ての四角（始まった物だけ。横に並べる）。
    let now = board.as_of;
    let current: Vec<_> = board
        .permits
        .ready()
        .map(|permits| permits.iter().filter(|p| p.started(now)).collect())
        .unwrap_or_default();
    let (bar_w, gap) = (unit * 0.16, unit * 0.03);
    let total = current.len() as f32 * bar_w + current.len().saturating_sub(1) as f32 * gap;
    for (n, permit) in current.iter().enumerate() {
        quads.push(Quad {
            x: cx - total / 2.0 + bar_w / 2.0 + n as f32 * (bar_w + gap),
            y: height * 0.82,
            half_w: bar_w / 2.0,
            half_h: unit * if permit.light { 0.018 } else { 0.04 },
            color: if permit.light { LIGHT } else { HEAVY },
            shape: Shape::Bar,
            pulse: 0.0,
            arc: Arc::default(),
        });
    }
    quads
}

#[cfg(test)]
mod tests {
    use resource_scheduler_view_core::section::Section;
    use resource_scheduler_view_core::text::Text;

    use super::*;
    use crate::state::tests::board;

    #[test]
    fn 四角_1_つは_頂点_6_つ() {
        let quad = Quad {
            x: 10.0,
            y: 20.0,
            half_w: 2.0,
            half_h: 3.0,
            color: [0.1, 0.2, 0.3, 0.4],
            shape: Shape::Orb,
            pulse: 1.0,
            arc: Arc::default(),
        };
        let out = floats(&[quad]);
        assert_eq!(out.len(), 6 * FLOATS);
        // 初めの頂点は左上。
        assert_eq!(
            &out[..FLOATS],
            [
                8.0, 17.0, -1.0, -1.0, 0.1, 0.2, 0.3, 0.4, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0
            ]
        );
        // 3 つ目は右下。
        assert_eq!(&out[2 * FLOATS..2 * FLOATS + 4], [12.0, 23.0, 1.0, 1.0]);
        assert!(floats(&[]).is_empty());
    }

    #[test]
    fn 色の間() {
        assert_eq!(mix(CALM, HOT, 0.0), CALM);
        assert_eq!(mix(CALM, HOT, 1.0), HOT);
        assert_eq!(mix(CALM, HOT, 7.0), HOT);
        assert_eq!(mix([0.0; 4], [1.0; 4], 0.25), [0.25; 4]);
    }

    #[test]
    fn 下地は_load_の光と_今の割り当ての四角() {
        let quads = base(&board(), 800.0, 600.0);
        // 光 1 つと、始まった割り当て 1 つ（先の割り当ては描かない）。
        assert_eq!(quads.len(), 2);
        assert_eq!(quads[0].shape, Shape::Orb);
        assert_eq!(quads[0].x, 400.0);
        assert!((quads[0].y - 252.0).abs() < 0.01, "{}", quads[0].y);
        assert_eq!((quads[1].shape, quads[1].color), (Shape::Bar, LIGHT));
        assert!((quads[1].x - 400.0).abs() < 0.01, "{}", quads[1].x);
    }

    #[test]
    fn load_が線に近いほど_光は大きく赤い() {
        let size = |load: f64| {
            let mut board = board();
            if let Section::Ready(state) = &mut board.state {
                state.load1 = Some(load);
            }
            base(&board, 800.0, 600.0)[0]
        };
        let (calm, busy, over) = (size(0.0), size(25.0), size(80.0));
        assert!(calm.half_w < busy.half_w && busy.half_w < over.half_w);
        assert_eq!(calm.color, CALM);
        assert_eq!(over.color, HOT);
    }

    #[test]
    fn 読めない節は描かない() {
        let mut board = board();
        board.state = Section::Failed(Text::new("upstream-unreachable"));
        board.permits = Section::Failed(Text::new("upstream-unreachable"));
        assert!(base(&board, 800.0, 600.0).is_empty());
    }
}
