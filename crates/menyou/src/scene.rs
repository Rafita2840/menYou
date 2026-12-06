//! What one bar shows: the start button, the apps and the clock, laid out and
//! drawn in one pass whenever something on it changes (T09–T13).

use menyou_core::apps::Slot;
use menyou_core::config::{Alignment, WindowCount};
use menyou_core::layout::{self, Item, Placed, Sizes};
use menyou_core::look::{Rgb, Tone};
use menyou_render::{Align, Color, Renderer, Shape, Surface};

use crate::apps::icon_key;

/// The clock's two lines.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Clock {
    pub time: String,
    pub date: String,
}

/// Everything a bar's drawing depends on besides its size.
pub struct View<'a> {
    pub alignment: Alignment,
    pub slots: &'a [Slot],
    pub hover: Option<Item>,
    pub clock: &'a Clock,
    pub accent: u32,
    /// The bitmap keys of the tray icons to show, in order.
    pub tray: &'a [String],
    /// Light text on a dark bar, or dark text on a light one.
    pub tone: Tone,
    /// Draw a shadow under the text, for a bar with nothing behind it.
    pub shadow: bool,
    /// How a button shows that its app has several windows.
    pub window_count: WindowCount,
}

/// The colours of the things drawn on the bar.
struct Palette {
    text: Color,
    hover: Color,
    active: Color,
    running: Color,
    placeholder: Color,
    shadow: Color,
}

const WHITE: u32 = 0xFFFFFF;
const BLACK: u32 = 0x000000;
const LIGHT: Palette = Palette {
    text: Color::new(WHITE, 1.0),
    hover: Color::new(WHITE, 0.08),
    active: Color::new(WHITE, 0.06),
    running: Color::new(0x9D9D9D, 1.0),
    placeholder: Color::new(WHITE, 0.25),
    shadow: Color::new(BLACK, 0.6),
};
const DARK: Palette = Palette {
    text: Color::new(0x1A1A1A, 1.0),
    hover: Color::new(BLACK, 0.06),
    active: Color::new(BLACK, 0.05),
    running: Color::new(0x616161, 1.0),
    placeholder: Color::new(BLACK, 0.2),
    shadow: Color::new(WHITE, 0.6),
};
/// Windows' "needs attention" orange.
const FLASHING: Color = Color::new(0xF7630C, 0.55);

/// Lengths for a bar `height` pixels tall, as Windows 11 draws a 48 px taskbar.
struct Metrics {
    /// 1 at a 48 px bar.
    unit: f32,
    slot: i32,
    icon: u32,
    tray_slot: i32,
    tray_icon: u32,
    font: f32,
}

impl Metrics {
    fn new(height: i32) -> Self {
        let unit = height as f32 / 48.0;
        Self {
            unit,
            slot: (44.0 * unit).round() as i32,
            icon: (24.0 * unit).round().max(8.0) as u32,
            tray_slot: (32.0 * unit).round() as i32,
            tray_icon: (16.0 * unit).round().max(8.0) as u32,
            font: 12.0 * unit,
        }
    }

    fn u(&self, px: f32) -> f32 {
        (px * self.unit).round()
    }
}

/// The icon size for a bar of this height, which icons are loaded at.
pub fn icon_side(height: i32) -> u32 {
    Metrics::new(height).icon
}

/// The tray icon size for a bar of this height.
pub fn tray_side(height: i32) -> u32 {
    Metrics::new(height).tray_icon
}

/// Lays out and draws a bar `width` by `height` pixels. Returns where each item is,
/// for clicks.
pub fn paint(
    renderer: &Renderer,
    surface: &Surface,
    width: i32,
    height: i32,
    view: &View,
) -> Vec<Placed> {
    let m = Metrics::new(height);
    let colors = match view.tone {
        Tone::Light => &LIGHT,
        Tone::Dark => &DARK,
    };
    let painter = renderer.painter();
    let clock_text = painter
        .map(|p| {
            p.text_width(&view.clock.time, m.font, 400)
                .max(p.text_width(&view.clock.date, m.font, 400))
        })
        .unwrap_or(m.font * 6.0);
    let sizes = Sizes {
        width,
        slot: m.slot,
        tray_slot: m.tray_slot,
        clock: (clock_text + m.u(24.0)).ceil() as i32,
        margin: m.u(6.0) as i32,
    };
    let placed = layout::layout(sizes, view.alignment, view.slots.len(), view.tray.len());

    let keys: Vec<String> = view
        .slots
        .iter()
        .map(|s| icon_key(&s.app, m.icon))
        .collect();
    let h = height as f32;
    let mut shapes: Vec<Shape> = Vec::with_capacity(view.slots.len() * 3 + 8);
    // The highlight behind an item: 40 px square at a 48 px bar, or the clock's width.
    let highlight = |shapes: &mut Vec<Shape>, p: &Placed, color: Color| {
        let inset = if p.item == Item::Clock {
            m.u(2.0)
        } else {
            ((p.width as f32 - m.u(40.0)) / 2.0).max(m.u(2.0))
        };
        let side = m.u(40.0);
        shapes.push(Shape::Rect {
            x: p.x as f32 + inset,
            y: (h - side) / 2.0,
            w: p.width as f32 - 2.0 * inset,
            h: side,
            radius: m.u(4.0),
            color,
        });
    };
    for p in &placed {
        let hovered = view.hover == Some(p.item);
        match p.item {
            Item::Start => {
                if hovered {
                    highlight(&mut shapes, p, colors.hover);
                }
                start_glyph(&mut shapes, p, h, &m, view.accent);
            }
            Item::App(i) => {
                let slot = &view.slots[i];
                let plate = if slot.flashing {
                    Some(FLASHING)
                } else if hovered {
                    Some(colors.hover)
                } else if slot.active {
                    Some(colors.active)
                } else {
                    None
                };
                let count = slot.windows.len();
                if let Some(color) = plate {
                    if view.window_count == WindowCount::Stack && count > 1 {
                        // As Windows draws it: a second plate peeking out on the right.
                        let inset = ((p.width as f32 - m.u(40.0)) / 2.0).max(m.u(2.0));
                        let right = p.x as f32 + p.width as f32 - inset;
                        let side = m.u(40.0) - m.u(8.0);
                        shapes.push(Shape::Rect {
                            x: right - m.u(6.0),
                            y: (h - side) / 2.0,
                            w: m.u(6.0) + m.u(3.0),
                            h: side,
                            radius: m.u(4.0),
                            color: Color::new(color.rgb, color.alpha * 0.8),
                        });
                    }
                    highlight(&mut shapes, p, color);
                }
                let side = m.icon as f32;
                let (x, y) = (
                    p.x as f32 + (p.width as f32 - side) / 2.0,
                    ((h - side) / 2.0).round(),
                );
                let key = &keys[i];
                if painter.is_some_and(|pt| pt.has_bitmap(key)) {
                    shapes.push(Shape::Bitmap {
                        x,
                        y,
                        w: side,
                        h: side,
                        key,
                    });
                } else {
                    shapes.push(Shape::Rect {
                        x: x + m.u(2.0),
                        y: y + m.u(2.0),
                        w: side - m.u(4.0),
                        h: side - m.u(4.0),
                        radius: m.u(4.0),
                        color: colors.placeholder,
                    });
                }
                if view.window_count == WindowCount::Number && count > 1 {
                    count_badge(&mut shapes, x + side, y, count, &m, view.accent);
                }
                if slot.running() {
                    let (w, color) = if slot.active {
                        (m.u(16.0), Color::new(view.accent, 1.0))
                    } else {
                        (m.u(6.0), colors.running)
                    };
                    let bar_h = m.u(3.0).max(2.0);
                    shapes.push(Shape::Rect {
                        x: p.x as f32 + (p.width as f32 - w) / 2.0,
                        y: h - bar_h - m.u(2.0),
                        w,
                        h: bar_h,
                        radius: bar_h / 2.0,
                        color,
                    });
                }
            }
            Item::Tray(i) => {
                if hovered {
                    let side = m.u(32.0).min(p.width as f32);
                    shapes.push(Shape::Rect {
                        x: p.x as f32 + (p.width as f32 - side) / 2.0,
                        y: (h - side) / 2.0,
                        w: side,
                        h: side,
                        radius: m.u(4.0),
                        color: colors.hover,
                    });
                }
                let side = m.tray_icon as f32;
                shapes.push(Shape::Bitmap {
                    x: p.x as f32 + ((p.width as f32 - side) / 2.0).round(),
                    y: ((h - side) / 2.0).round(),
                    w: side,
                    h: side,
                    key: &view.tray[i],
                });
            }
            Item::Clock => {
                if hovered {
                    highlight(&mut shapes, p, colors.hover);
                }
                let pad = m.u(12.0);
                let line = m.font * 1.35;
                let top = (h - 2.0 * line) / 2.0;
                for (k, text) in [&view.clock.time, &view.clock.date].into_iter().enumerate() {
                    let y = top + k as f32 * line;
                    let mut line_at = |dy: f32, color: Color| {
                        shapes.push(Shape::Text {
                            x: p.x as f32 + pad + dy,
                            y: y + dy,
                            w: p.width as f32 - 2.0 * pad,
                            h: line,
                            text,
                            size: m.font,
                            weight: 400,
                            align: Align::Right,
                            color,
                        });
                    };
                    if view.shadow {
                        line_at(m.u(1.0).max(1.0), colors.shadow);
                    }
                    line_at(0.0, colors.text);
                }
            }
        }
    }
    if let Err(e) = surface.paint(renderer, width as u32, height as u32, &shapes) {
        log::warn!("could not draw a bar: {e}");
    }
    placed
}

/// The number of windows in a dot of the accent colour, over the icon's top right
/// corner at (`right`, `top`).
fn count_badge(
    shapes: &mut Vec<Shape>,
    right: f32,
    top: f32,
    count: usize,
    m: &Metrics,
    accent: u32,
) {
    let text = if count > 9 { "9+" } else { DIGITS[count] };
    let h = m.u(15.0).round();
    let w = if count > 9 { m.u(21.0).round() } else { h };
    let (x, y) = (
        (right - w + m.u(5.0)).round(),
        (top - m.u(4.0)).round().max(0.0),
    );
    shapes.push(Shape::Rect {
        x,
        y,
        w,
        h,
        radius: h / 2.0,
        color: Color::new(accent, 1.0),
    });
    let ink = if Rgb(accent).luminance() > 0.4 {
        0x1A1A1A
    } else {
        WHITE
    };
    shapes.push(Shape::Text {
        x,
        y,
        w,
        h,
        text,
        size: m.u(10.0),
        weight: 600,
        align: Align::Center,
        color: Color::new(ink, 1.0),
    });
}

const DIGITS: [&str; 10] = ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"];

/// Four rounded squares in the accent colour.
fn start_glyph(shapes: &mut Vec<Shape>, p: &Placed, h: f32, m: &Metrics, accent: u32) {
    let size = m.u(20.0);
    let gap = m.u(2.0);
    let square = (size - gap) / 2.0;
    let x0 = p.x as f32 + (p.width as f32 - size) / 2.0;
    let y0 = ((h - size) / 2.0).round();
    for (col, row) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
        shapes.push(Shape::Rect {
            x: x0 + col * (square + gap),
            y: y0 + row * (square + gap),
            w: square,
            h: square,
            radius: m.u(2.0),
            color: Color::new(accent, 1.0),
        });
    }
}
