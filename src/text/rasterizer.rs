use fontdue::{LineMetrics, Metrics};

#[cfg(feature = "lazy-fonts")]
use ab_glyph::{Font, FontVec, OutlinedGlyph, PxScaleFactor};

#[derive(Debug)]
pub(super) enum Rasterizer {
    Eager(fontdue::Font),
    #[cfg(feature = "lazy-fonts")]
    Lazy(FontVec),
}

impl Rasterizer {
    pub(super) fn horizontal_line_metrics(&self, px: f32) -> Option<LineMetrics> {
        match self {
            Self::Eager(font) => font.horizontal_line_metrics(px),
            #[cfg(feature = "lazy-fonts")]
            Self::Lazy(font) => {
                let scale = px / font.units_per_em()?;
                let ascent = font.ascent_unscaled();
                let descent = font.descent_unscaled();
                let gap = font.line_gap_unscaled();
                Some(LineMetrics {
                    ascent: ascent * scale,
                    descent: descent * scale,
                    line_gap: gap * scale,
                    new_line_size: (ascent - descent + gap) * scale,
                })
            }
        }
    }

    pub(super) fn horizontal_kern(&self, left: char, right: char, px: f32) -> Option<f32> {
        match self {
            Self::Eager(font) => font.horizontal_kern(left, right, px),
            #[cfg(feature = "lazy-fonts")]
            Self::Lazy(font) => {
                let kern = font.kern_unscaled(font.glyph_id(left), font.glyph_id(right));
                Some(kern * (px / font.units_per_em()?))
            }
        }
    }

    pub(super) fn rasterize(&self, character: char, px: f32) -> (Metrics, Vec<u8>) {
        match self {
            Self::Eager(font) => font.rasterize(character, px),
            #[cfg(feature = "lazy-fonts")]
            Self::Lazy(font) => {
                // Macroquad specifies pixels per em. ab_glyph's default scale
                // uses the line height instead, so set the outline scale directly.
                let scale = px / font.units_per_em().expect("FontVec always has an em size");
                let id = font.glyph_id(character);
                let mut metrics = Metrics {
                    advance_width: font.h_advance_unscaled(id) * scale,
                    ..Metrics::default()
                };
                let Some(outline) = font.outline(id) else {
                    return (metrics, Vec::new());
                };
                let glyph = OutlinedGlyph::new(
                    id.with_scale(px),
                    outline,
                    PxScaleFactor {
                        horizontal: scale,
                        vertical: scale,
                    },
                );
                let bounds = glyph.px_bounds();
                let width = bounds.width() as usize;
                let height = bounds.height() as usize;
                if width == 0
                    || height == 0
                    || width > u16::MAX as usize
                    || height > u16::MAX as usize
                {
                    return (metrics, Vec::new());
                }
                metrics.width = width;
                metrics.height = height;
                metrics.xmin = bounds.min.x as i32;
                metrics.ymin = -bounds.max.y as i32;
                let mut bitmap = vec![0; width * height];
                glyph.draw(|x, y, coverage| {
                    bitmap[y as usize * width + x as usize] = (coverage * 255.0).round() as u8;
                });
                (metrics, bitmap)
            }
        }
    }
}
