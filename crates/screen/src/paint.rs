//! GPU で描く物の一覧。絵は、光る四角（[`Quad`]）を足し算で重ねて作る。ブラウザには触れない（native で試験する）。
//!
//! 位置は canvas の CSS の px（左上が原点、下へ y が増える）。頂点の並びは [`FLOATS`]（`glow.vert` の location の順）。
//!
//! 見方ごとの絵は、この部品で描く（時計の輪は `ring.rs`、時間の帯は `lanes.rs`）。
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
    /// 面: 四角の全体が明るく、縁だけ淡い（時間の帯の割り当て）。
    Block,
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
            Shape::Block => 4.0,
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

#[cfg(test)]
mod tests {
    use super::*;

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
}
