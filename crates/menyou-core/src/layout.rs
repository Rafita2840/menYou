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
}
