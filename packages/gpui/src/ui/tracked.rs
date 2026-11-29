//! Letter-spaced text (CSS `letter-spacing`), for headings (`--lv-tracking-heading`). GPUI's text
//! has no letter spacing, so this element shapes the text with GPUI, breaks the lines itself
//! (core::tracking) and paints each glyph moved right by the spacing before it.
//!
//! It reads the font, size, line height, color and underline from the text style it inherits,
//! as a string child would. It does not take runs, selection or truncation.
use std::{cell::RefCell, rc::Rc};

use gpui::{
    App, AvailableSpace, Bounds, Element, ElementId, FontId, GlobalElementId, GlyphId,
    InspectorElementId, LayoutId, Pixels, SharedString, Size, TextStyle, Window, point, px, size,
    underline_y_offset,
};

use crate::core::tracking::{self, Cluster};

/// Text with `em` of letter spacing after each character.
pub struct Tracked {
    text: SharedString,
    em: f32,
    layout: Rc<RefCell<Option<Laid>>>,
}

impl Tracked {
    pub fn new(text: impl Into<SharedString>, em: f32) -> Self {
        Self {
            text: text.into(),
            em,
            layout: Rc::default(),
        }
    }
}

struct Glyph {
    /// From the start of its line, spacing included.
    x: Pixels,
    font_id: FontId,
    id: GlyphId,
    emoji: bool,
}

struct Line {
    glyphs: Vec<Glyph>,
    width: Pixels,
}

struct Laid {
    wrap: Option<Pixels>,
    lines: Vec<Line>,
    size: Size<Pixels>,
    style: TextStyle,
    font_size: Pixels,
    line_height: Pixels,
    ascent: Pixels,
    descent: Pixels,
}

fn lay_out(
    text: &SharedString,
    em: f32,
    style: &TextStyle,
    wrap: Option<Pixels>,
    window: &mut Window,
) -> Laid {
    let font_size = style.font_size.to_pixels(window.rem_size());
    let line_height = window.pixel_snap(
        style
            .line_height
            .to_pixels(font_size.into(), window.rem_size()),
    );
    let spacing = f32::from(font_size) * em;
    let shaped =
        window
            .text_system()
            .shape_line(text.clone(), font_size, &[style.to_run(text.len())], None);
    // Clusters are the distinct text indices the glyphs start at, in order.
    let mut starts: Vec<(usize, f32)> = Vec::new();
    for run in &shaped.runs {
        for glyph in &run.glyphs {
            if starts.last().is_none_or(|(i, _)| *i < glyph.index) {
                starts.push((glyph.index, f32::from(glyph.position.x)));
            }
        }
    }
    let total = f32::from(shaped.width);
    let clusters: Vec<Cluster> = starts
        .iter()
        .enumerate()
        .map(|(k, &(index, x))| Cluster {
            index,
            advance: starts.get(k + 1).map_or(total, |next| next.1) - x,
        })
        .collect();
    let breaks = tracking::break_indices(text);
    let ranges = tracking::lines(&clusters, &breaks, spacing, wrap.map(f32::from));
    let cluster_of = |index: usize| match starts.binary_search_by(|s| s.0.cmp(&index)) {
        Ok(k) => k,
        Err(k) => k.saturating_sub(1),
    };
    let lines: Vec<Line> = ranges
        .iter()
        .map(|range| {
            let origin = starts.get(range.start).map_or(0.0, |s| s.1);
            let glyphs = shaped
                .runs
                .iter()
                .flat_map(|run| run.glyphs.iter().map(move |g| (run.font_id, g)))
                .filter_map(|(font_id, g)| {
                    let k = cluster_of(g.index);
                    range.contains(&k).then(|| Glyph {
                        x: px(f32::from(g.position.x) - origin
                            + (k - range.start) as f32 * spacing),
                        font_id,
                        id: g.id,
                        emoji: g.is_emoji,
                    })
                })
                .collect();
            Line {
                glyphs,
                width: px(tracking::width(&clusters[range.clone()], spacing)),
            }
        })
        .collect();
    let width = lines.iter().map(|l| l.width).fold(px(0.0), Pixels::max);
    Laid {
        wrap,
        size: size(width.ceil(), line_height * lines.len() as f32),
        lines,
        style: style.clone(),
        font_size,
        line_height,
        ascent: shaped.ascent,
        descent: shaped.descent,
    }
}

impl Element for Tracked {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        _: &mut App,
    ) -> (LayoutId, ()) {
        let style = window.text_style();
        let text = self.text.clone();
        let em = self.em;
        let layout = self.layout.clone();
        let id = window.request_measured_layout(
            Default::default(),
            move |known, available, window, _| {
                let wrap = known.width.or(match available.width {
                    AvailableSpace::Definite(x) => Some(x),
                    _ => None,
                });
                if let Some(laid) = layout.borrow().as_ref()
                    && laid.wrap == wrap
                {
                    return laid.size;
                }
                let laid = lay_out(&text, em, &style, wrap, window);
                let size = laid.size;
                *layout.borrow_mut() = Some(laid);
                size
            },
        );
        (id, ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut Window,
        _: &mut App,
    ) {
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        _: &mut App,
    ) {
        let Some(laid) = self.layout.borrow_mut().take() else {
            return;
        };
        // Laid out for a wider probe than the box it got: lay out again for this width.
        let laid = if laid.size.width <= bounds.size.width + px(0.5) {
            laid
        } else {
            lay_out(
                &self.text,
                self.em,
                &laid.style,
                Some(bounds.size.width),
                window,
            )
        };
        let baseline = (laid.line_height - laid.ascent - laid.descent) / 2.0 + laid.ascent;
        let color = laid.style.color;
        for (i, line) in laid.lines.iter().enumerate() {
            let top = bounds.origin.y + laid.line_height * i as f32;
            for glyph in &line.glyphs {
                let origin = point(bounds.origin.x + glyph.x, top + baseline);
                let painted = if glyph.emoji {
                    window.paint_emoji(origin, glyph.font_id, glyph.id, laid.font_size)
                } else {
                    window.paint_glyph(origin, glyph.font_id, glyph.id, laid.font_size, color)
                };
                painted.ok();
            }
            if let Some(underline) = &laid.style.underline {
                let mut underline = *underline;
                underline.color = underline.color.or(Some(color));
                let y = underline_y_offset(laid.line_height, laid.ascent, laid.descent);
                window.paint_underline(point(bounds.origin.x, top + y), line.width, &underline);
            }
        }
        *self.layout.borrow_mut() = Some(laid);
    }
}
