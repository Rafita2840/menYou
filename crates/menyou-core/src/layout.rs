//! Where things go on a bar, in physical pixels, and what is under the pointer.

use crate::config::Alignment;

/// Something on the bar a click can land on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    Start,
    /// An app slot, by index.
    App(usize),
    /// A tray icon, by index.
    Tray(usize),
    Clock,
}

/// An item and its horizontal span.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placed {
    pub item: Item,
    pub x: i32,
    pub width: i32,
}

impl Placed {
    pub fn contains(&self, x: i32) -> bool {
        (self.x..self.x + self.width).contains(&x)
    }
}

/// Sizes for one bar, all in physical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sizes {
    /// The whole bar.
    pub width: i32,
    /// The start button and each app.
    pub slot: i32,
    /// Each tray icon.
    pub tray_slot: i32,
    /// The clock, as wide as its text needs.
    pub clock: i32,
    /// Gap at the bar's ends.
    pub margin: i32,
}

/// Lays the bar out: the start button and the apps together, at the left or
/// centred on the bar; the tray and the clock at the right. Centred apps move
/// left rather than run under the tray, and never start before the margin.
pub fn layout(sizes: Sizes, alignment: Alignment, apps: usize, tray: usize) -> Vec<Placed> {
    let mut placed = Vec::with_capacity(apps + tray + 2);

    // Right side, from the right edge in.
    let clock_x = sizes.width - sizes.margin - sizes.clock;
    let tray_x = clock_x - tray as i32 * sizes.tray_slot;
    let right_start = tray_x;

    let group = (apps as i32 + 1) * sizes.slot;
    let left = match alignment {
        Alignment::Left => sizes.margin,
        Alignment::Center => {
            let centred = (sizes.width - group) / 2;
            centred.min(right_start - group).max(sizes.margin)
        }
    };
    placed.push(Placed {
        item: Item::Start,
        x: left,
        width: sizes.slot,
    });
    for i in 0..apps {
        placed.push(Placed {
            item: Item::App(i),
            x: left + (i as i32 + 1) * sizes.slot,
            width: sizes.slot,
        });
    }
    for i in 0..tray {
        placed.push(Placed {
            item: Item::Tray(i),
            x: tray_x + i as i32 * sizes.tray_slot,
            width: sizes.tray_slot,
        });
    }
    placed.push(Placed {
        item: Item::Clock,
        x: clock_x,
        width: sizes.clock,
    });
    placed
}

/// The item at `x`, if any. Later items win where spans overlap, so on a bar too
/// narrow for everything the tray and the clock stay reachable.
pub fn hit(placed: &[Placed], x: i32) -> Option<Item> {
    placed.iter().rev().find(|p| p.contains(x)).map(|p| p.item)
}

/// Scales a length in pixels at 100% to `dpi`.
pub fn scale(px: u32, dpi: u32) -> i32 {
    (px * dpi).div_ceil(96) as i32
}

/// Where a popup `width` wide goes so it is centred on a button whose centre is at
/// `center`, without running past `left` or `right` (a monitor's edges, less a gap).
pub fn popup_x(center: i32, width: i32, left: i32, right: i32) -> i32 {
    let x = center - width / 2;
    x.min(right - width).max(left)
}

/// The width of each of `count` tiles in a row, `gap` apart: `preferred` when they
/// fit in `available`, else narrower, but never under `min`.
pub fn tile_width(count: usize, preferred: i32, min: i32, available: i32, gap: i32) -> i32 {
    let count = count.max(1) as i32;
    let fits = (available - (count - 1) * gap) / count;
    preferred.min(fits).max(min)
}

/// The largest rectangle with the aspect of `source` (width, height) that fits
/// centred in the box `(x, y, w, h)`. An empty source fills the box.
pub fn fit(source: (i32, i32), (x, y, w, h): (i32, i32, i32, i32)) -> (i32, i32, i32, i32) {
    let (sw, sh) = source;
    if sw <= 0 || sh <= 0 || w <= 0 || h <= 0 {
        return (x, y, w.max(0), h.max(0));
    }
    // Compare w/h with sw/sh without floats.
    let (fw, fh) = if i64::from(w) * i64::from(sh) > i64::from(h) * i64::from(sw) {
        ((i64::from(h) * i64::from(sw) / i64::from(sh)) as i32, h)
    } else {
        (w, (i64::from(w) * i64::from(sh) / i64::from(sw)) as i32)
    };
    (x + (w - fw) / 2, y + (h - fh) / 2, fw, fh)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZES: Sizes = Sizes {
        width: 1000,
        slot: 40,
        tray_slot: 30,
        clock: 80,
        margin: 10,
    };

    fn x_of(placed: &[Placed], item: Item) -> i32 {
        placed.iter().find(|p| p.item == item).unwrap().x
    }

    #[test]
    fn centred_group_sits_in_the_middle() {
        let placed = layout(SIZES, Alignment::Center, 3, 0);
        // 4 slots of 40 = 160, centred in 1000.
        assert_eq!(x_of(&placed, Item::Start), 420);
        assert_eq!(x_of(&placed, Item::App(2)), 540);
        assert_eq!(x_of(&placed, Item::Clock), 910);
    }

    #[test]
    fn left_alignment_starts_at_the_margin() {
        let placed = layout(SIZES, Alignment::Left, 2, 2);
        assert_eq!(x_of(&placed, Item::Start), 10);
        assert_eq!(x_of(&placed, Item::App(0)), 50);
        assert_eq!(x_of(&placed, Item::Tray(0)), 850);
        assert_eq!(x_of(&placed, Item::Tray(1)), 880);
    }

    #[test]
    fn crowded_centre_moves_left_of_the_tray() {
        // 20 apps: 21 slots of 40 = 840, centred would start at 80 and end at 920.
        let placed = layout(SIZES, Alignment::Center, 20, 1);
        let start = x_of(&placed, Item::Start);
        let tray = x_of(&placed, Item::Tray(0));
        assert!(start + 21 * 40 <= tray, "{start} {tray}");
        assert!(start >= 10);
    }

    #[test]
    fn hits() {
        let placed = layout(SIZES, Alignment::Center, 3, 0);
        assert_eq!(hit(&placed, 420), Some(Item::Start));
        assert_eq!(hit(&placed, 459), Some(Item::Start));
        assert_eq!(hit(&placed, 460), Some(Item::App(0)));
        assert_eq!(hit(&placed, 950), Some(Item::Clock));
        assert_eq!(hit(&placed, 5), None);
        assert_eq!(hit(&placed, 700), None);
    }

    #[test]
    fn scaling() {
        assert_eq!(scale(48, 96), 48);
        assert_eq!(scale(48, 120), 60);
        assert_eq!(scale(48, 144), 72);
        assert_eq!(scale(5, 120), 7);
    }

    #[test]
    fn popups_stay_on_the_monitor() {
        assert_eq!(popup_x(500, 200, 0, 1000), 400);
        assert_eq!(popup_x(50, 200, 8, 1000), 8);
        assert_eq!(popup_x(980, 200, 0, 992), 792);
        // Wider than the monitor: keep the left edge in view.
        assert_eq!(popup_x(500, 2000, 0, 1000), 0);
    }

    #[test]
    fn tiles_shrink_to_fit() {
        assert_eq!(tile_width(3, 200, 100, 1000, 10), 200);
        assert_eq!(tile_width(6, 200, 100, 1000, 10), 158);
        assert_eq!(tile_width(20, 200, 100, 1000, 10), 100);
        assert_eq!(tile_width(0, 200, 100, 1000, 10), 200);
    }

    #[test]
    fn fit_keeps_the_aspect() {
        // Wide source in a square box: full width, centred vertically.
        assert_eq!(fit((1600, 900), (0, 0, 160, 160)), (0, 35, 160, 90));
        // Tall source: full height, centred horizontally.
        assert_eq!(fit((500, 1000), (10, 10, 100, 100)), (35, 10, 50, 100));
        assert_eq!(fit((0, 0), (1, 2, 3, 4)), (1, 2, 3, 4));
    }
}
