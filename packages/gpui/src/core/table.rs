//! 表の列幅と位置揃え。幅の単位は論理ピクセル。

/// 列幅の決め方。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Width {
    /** 指定した幅を保つ。余白と罫線を含む幅。 */
    Fixed(f32),
    /** 最小幅を保ち、余った幅を重みに応じて受け取る。 */
    Flex(f32),
    /** 最小幅を保ち、余った幅を重み1で受け取る。 */
    #[default]
    Auto,
}

/// 見出しとセルの横方向の位置。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    /** 左に揃える。 */
    #[default]
    Left,
    /** 中央に揃える。 */
    Center,
    /** 右に揃える。 */
    Right,
}

/// 列幅と、伸びる列に確保する最小幅。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sizing {
    /** 列幅の決め方。 */
    pub width: Width,
    /** Auto と Flex の最小幅。Fixed では使わない。 */
    pub min_width: f32,
}

/// 表の幅の計算結果。
#[derive(Debug, PartialEq)]
pub struct Layout {
    /** 入力順の列幅。 */
    pub widths: Vec<f32>,
    /** 全列の合計幅。 */
    pub total_width: f32,
    /** 横スクロールで進める幅。 */
    pub overflow: f32,
}

fn nonnegative(value: f32) -> f64 {
    if value.is_finite() && value > 0.0 {
        f64::from(value)
    } else {
        0.0
    }
}

/// 最初に固定幅・最小幅を確保する。表示幅を超える分は横スクロールで表示する。
/// 余りは重みの累計に沿ってピクセルに丸め、最後に伸びる列に端数を渡す。
pub fn layout(columns: &[Sizing], viewport_width: f32) -> Layout {
    let viewport_width = nonnegative(viewport_width);
    let parts: Vec<_> = columns
        .iter()
        .map(|column| {
            let min = nonnegative(column.min_width);
            match column.width {
                Width::Fixed(width) => (nonnegative(width), 0.0),
                Width::Flex(weight) => (min, nonnegative(weight)),
                Width::Auto => (min, 1.0),
            }
        })
        .collect();
    let minimum: f64 = parts.iter().map(|&(width, _)| width).sum();
    let weight: f64 = parts.iter().map(|&(_, weight)| weight).sum();
    let extra = (viewport_width - minimum).max(0.0);
    let mut assigned = 0.0;
    let mut cumulative = 0.0;
    let widths: Vec<f32> = parts
        .into_iter()
        .map(|(width, share)| {
            if share == 0.0 {
                return width as f32;
            }
            cumulative += share;
            let next = if cumulative == weight {
                extra
            } else {
                (extra * cumulative / weight).round().min(extra)
            };
            let final_width = width + next - assigned;
            assigned = next;
            final_width as f32
        })
        .collect();
    let total_width = widths.iter().sum::<f32>();
    let overflow = total_width - viewport_width as f32;
    Layout {
        widths,
        total_width,
        overflow: if overflow > 0.5 { overflow } else { 0.0 },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const COLUMNS: [Sizing; 3] = [
        Sizing {
            width: Width::Fixed(80.0),
            min_width: 100.0,
        },
        Sizing {
            width: Width::Flex(2.0),
            min_width: 60.0,
        },
        Sizing {
            width: Width::Auto,
            min_width: 40.0,
        },
    ];

    #[test]
    fn shares_the_remaining_width_after_minimums() {
        let result = layout(&COLUMNS, 300.0);
        assert_eq!(result.widths, [80.0, 140.0, 80.0]);
        assert_eq!(result.total_width, 300.0);
        assert_eq!(result.overflow, 0.0);
    }

    #[test]
    fn narrow_viewports_keep_minimums_and_overflow() {
        let result = layout(&COLUMNS, 100.0);
        assert_eq!(result.widths, [80.0, 60.0, 40.0]);
        assert_eq!(result.total_width, 180.0);
        assert_eq!(result.overflow, 80.0);
    }

    #[test]
    fn half_a_pixel_does_not_start_horizontal_scrolling() {
        assert_eq!(layout(&COLUMNS, 179.5).overflow, 0.0);
        assert_eq!(layout(&COLUMNS, 179.25).overflow, 0.75);
    }

    #[test]
    fn rounding_preserves_the_total_and_the_fixed_width() {
        let result = layout(&COLUMNS, 183.5);
        assert_eq!(result.widths, [80.0, 62.0, 41.5]);
        assert_eq!(result.total_width, 183.5);
        assert_eq!(result.overflow, 0.0);
    }

    #[test]
    fn fixed_columns_and_zero_weights_do_not_grow() {
        let zero_weight = Sizing {
            width: Width::Flex(0.0),
            min_width: 20.0,
        };
        assert_eq!(layout(&[COLUMNS[0], zero_weight], 300.0).total_width, 100.0);
        assert_eq!(layout(&[], 300.0).total_width, 0.0);
    }
}
