use iced::widget::canvas::{Cache, Canvas, Frame, Geometry, Path, Program, Stroke};
use iced::{Color, Element, Length, Point, Rectangle, Renderer, Size, Theme};
use tray_icon::Icon as TrayIconAsset;

use crate::theme::Palette;

static LOGO_64_RGBA: &[u8] = include_bytes!("../assets/logo-64.rgba");
static LOGO_32_RGBA: &[u8] = include_bytes!("../assets/logo-32.rgba");

pub fn load_window_icon() -> Option<iced::window::Icon> {
    iced::window::icon::from_rgba(LOGO_64_RGBA.to_vec(), 64, 64).ok()
}

pub fn load_tray_icon() -> TrayIconAsset {
    TrayIconAsset::from_rgba(LOGO_32_RGBA.to_vec(), 32, 32)
        .expect("valid 32x32 RGBA tray logo")
}

/// Crisp cached PD Manager software logo rendered on Iced Canvas from the cleaned 32x32 RGBA mark.
pub struct PdLogoProgram;

#[derive(Default)]
pub struct PdLogoState {
    cache: Cache,
}

impl<Message> Program<Message> for PdLogoProgram {
    type State = PdLogoState;

    fn draw(
        &self,
        state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<Geometry> {
        let geom = state.cache.draw(renderer, bounds.size(), |frame| {
            let cell_w = bounds.width / 32.0;
            let cell_h = bounds.height / 32.0;
            for y in 0..32usize {
                for x in 0..32usize {
                    let idx = (y * 32 + x) * 4;
                    let a = LOGO_32_RGBA[idx + 3];
                    if a < 16 {
                        continue;
                    }
                    let color = Color::from_rgba8(
                        LOGO_32_RGBA[idx],
                        LOGO_32_RGBA[idx + 1],
                        LOGO_32_RGBA[idx + 2],
                        a as f32 / 255.0,
                    );
                    frame.fill_rectangle(
                        Point::new(x as f32 * cell_w, y as f32 * cell_h),
                        Size::new(cell_w + 0.35, cell_h + 0.35),
                        color,
                    );
                }
            }
        });
        vec![geom]
    }
}

pub fn pd_logo_mark<'a, Message: 'a>(size_px: f32) -> Element<'a, Message> {
    Canvas::new(PdLogoProgram)
        .width(Length::Fixed(size_px))
        .height(Length::Fixed(size_px))
        .into()
}

/// 24-block (or N-block) micro-segmented progress bar matching the approved Stage 0 UI.
pub struct SegmentedBarProgram {
    pub progress_pct: f32,
    pub blocks: usize,
    pub filled_color: Color,
    pub track_color: Color,
}

impl<Message> Program<Message> for SegmentedBarProgram {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let blocks = self.blocks.max(1);
        let gap = 1.5_f32;
        let total_gaps = gap * (blocks.saturating_sub(1) as f32);
        let block_w = ((bounds.width - total_gaps) / blocks as f32).max(2.0);
        let filled = ((self.progress_pct.clamp(0.0, 100.0) / 100.0) * blocks as f32).round() as usize;

        for i in 0..blocks {
            let x = i as f32 * (block_w + gap);
            if x >= bounds.width {
                break;
            }
            let color = if i < filled {
                self.filled_color
            } else {
                self.track_color
            };
            frame.fill_rectangle(Point::new(x, 0.0), Size::new(block_w, bounds.height), color);
        }

        vec![frame.into_geometry()]
    }
}

pub fn segmented_bar<'a, Message: 'a>(
    progress_pct: f32,
    blocks: usize,
    palette: Palette,
    filled_color: Color,
    width: f32,
    height: f32,
) -> Element<'a, Message> {
    Canvas::new(SegmentedBarProgram {
        progress_pct,
        blocks,
        filled_color,
        track_color: palette.track,
    })
    .width(Length::Fixed(width))
    .height(Length::Fixed(height))
    .into()
}

/// Live throughput sparkline rendered on Iced Canvas.
pub struct SparklineProgram {
    pub samples: Vec<f32>,
    pub accent: Color,
    pub baseline: Color,
}

impl<Message> Program<Message> for SparklineProgram {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let h = bounds.height;
        let w = bounds.width;

        let base = Path::line(Point::new(0.0, h - 1.0), Point::new(w, h - 1.0));
        frame.stroke(
            &base,
            Stroke::default().with_color(self.baseline).with_width(1.0),
        );

        if self.samples.len() >= 2 {
            let max_val = self
                .samples
                .iter()
                .copied()
                .fold(10.0_f32, f32::max)
                * 1.1;
            let step = w / (self.samples.len() - 1) as f32;
            let line = Path::new(|b| {
                for (i, &val) in self.samples.iter().enumerate() {
                    let x = i as f32 * step;
                    let y = h - 3.0 - (val / max_val) * (h - 6.0);
                    if i == 0 {
                        b.move_to(Point::new(x, y));
                    } else {
                        b.line_to(Point::new(x, y));
                    }
                }
            });
            frame.stroke(
                &line,
                Stroke::default().with_color(self.accent).with_width(1.75),
            );
        }

        vec![frame.into_geometry()]
    }
}

pub fn sparkline<'a, Message: 'a>(
    samples: Vec<f32>,
    palette: Palette,
    height: f32,
) -> Element<'a, Message> {
    Canvas::new(SparklineProgram {
        samples,
        accent: palette.accent,
        baseline: palette.border_hairline,
    })
    .width(Length::Fill)
    .height(Length::Fixed(height))
    .into()
}
