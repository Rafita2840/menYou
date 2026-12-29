//! Window actions (Phase 4): what the launcher's window commands do to the window
//! you were in, and where they put it.

/// Something to do to a window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowAction {
    Maximize,
    Minimize,
    Restore,
    Close,
    /// Keep it above other windows, or stop doing so.
    AlwaysOnTop,
    LeftHalf,
    RightHalf,
    TopHalf,
    BottomHalf,
    LeftThird,
    CenterThird,
    RightThird,
    /// Its size, in the middle of the screen.
    Center,
    /// 90% of the screen, in the middle.
    AlmostMaximize,
    /// The same place on the next monitor.
    NextMonitor,
}

/// `command:window-<name>`, the action, what is shown, and other words.
pub const ACTIONS: &[(&str, WindowAction, &str, &str)] = &[
    (
        "maximize",
        WindowAction::Maximize,
        "Maximize window",
        "window full screen bigger fill",
    ),
    (
        "minimize",
        WindowAction::Minimize,
        "Minimize window",
        "window hide smaller",
    ),
    (
        "restore",
        WindowAction::Restore,
        "Restore window",
        "window unmaximize normal size",
    ),
    (
        "close",
        WindowAction::Close,
        "Close window",
        "window quit exit",
    ),
    (
        "ontop",
        WindowAction::AlwaysOnTop,
        "Keep window on top",
        "window always on top pin float topmost",
    ),
    (
        "left",
        WindowAction::LeftHalf,
        "Window to left half",
        "window snap split half left",
    ),
    (
        "right",
        WindowAction::RightHalf,
        "Window to right half",
        "window snap split half right",
    ),
    (
        "top",
        WindowAction::TopHalf,
        "Window to top half",
        "window snap split half top up",
    ),
    (
        "bottom",
        WindowAction::BottomHalf,
        "Window to bottom half",
        "window snap split half bottom down",
    ),
    (
        "left-third",
        WindowAction::LeftThird,
        "Window to left third",
        "window snap third left",
    ),
    (
        "center-third",
        WindowAction::CenterThird,
        "Window to center third",
        "window snap third middle centre center",
    ),
    (
        "right-third",
        WindowAction::RightThird,
        "Window to right third",
        "window snap third right",
    ),
    (
        "center",
        WindowAction::Center,
        "Center window",
        "window centre middle move",
    ),
    (
        "almost-maximize",
        WindowAction::AlmostMaximize,
        "Almost maximize window",
        "window big large 90 percent",
    ),
    (
        "next-monitor",
        WindowAction::NextMonitor,
        "Move window to next monitor",
        "window display screen move other",
    ),
];

impl WindowAction {
    /// The action `window-<name>` names.
    pub fn parse(name: &str) -> Option<Self> {
        let name = name.strip_prefix("window-")?;
        ACTIONS
            .iter()
            .find(|(n, ..)| n.eq_ignore_ascii_case(name))
            .map(|&(_, a, ..)| a)
    }
}

/// A rectangle in screen pixels: left, top, right, bottom.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub fn width(&self) -> i32 {
        self.right - self.left
    }

    pub fn height(&self) -> i32 {
        self.bottom - self.top
    }
}

/// Where `action` puts a window whose visible frame is `current`, on a monitor whose
/// work area is `work`. `None` for actions that do not place the window.
pub fn place(action: WindowAction, work: Rect, current: Rect) -> Option<Rect> {
    let Rect {
        left,
        top,
        right,
        bottom,
    } = work;
    let (w, h) = (work.width(), work.height());
    let third = |i: i32| Rect {
        left: left + w * i / 3,
        top,
        right: left + w * (i + 1) / 3,
        bottom,
    };
    Some(match action {
        WindowAction::LeftHalf => Rect {
            right: left + w / 2,
            ..work
        },
        WindowAction::RightHalf => Rect {
            left: left + w / 2,
            ..work
        },
        WindowAction::TopHalf => Rect {
            bottom: top + h / 2,
            ..work
        },
        WindowAction::BottomHalf => Rect {
            top: top + h / 2,
            ..work
        },
        WindowAction::LeftThird => third(0),
        WindowAction::CenterThird => third(1),
        WindowAction::RightThird => third(2),
        WindowAction::Center => {
            let cw = current.width().min(w);
            let ch = current.height().min(h);
            let x = left + (w - cw) / 2;
            let y = top + (h - ch) / 2;
            Rect {
                left: x,
                top: y,
                right: x + cw,
                bottom: y + ch,
            }
        }
        WindowAction::AlmostMaximize => {
            let (mx, my) = (w / 20, h / 20);
            Rect {
                left: left + mx,
                top: top + my,
                right: right - mx,
                bottom: bottom - my,
            }
        }
        _ => return None,
    })
}

/// Where a window at `current` on a monitor with work area `from` goes on one with
/// work area `to`: the same place relative to the work area, scaled, and kept
/// inside it.
pub fn carry(current: Rect, from: Rect, to: Rect) -> Rect {
    let scale = |v: i32, a: i32, b: i32| -> i32 {
        if a == 0 {
            v
        } else {
            (i64::from(v) * i64::from(b) / i64::from(a)) as i32
        }
    };
    let w = scale(current.width(), from.width(), to.width()).min(to.width());
    let h = scale(current.height(), from.height(), to.height()).min(to.height());
    let x = to.left + scale(current.left - from.left, from.width(), to.width());
    let y = to.top + scale(current.top - from.top, from.height(), to.height());
    let x = x.clamp(to.left, to.right - w);
    let y = y.clamp(to.top, to.bottom - h);
    Rect {
        left: x,
        top: y,
        right: x + w,
        bottom: y + h,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORK: Rect = Rect {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1032,
    };

    #[test]
    fn halves_and_thirds() {
        let win = Rect {
            left: 100,
            top: 100,
            right: 900,
            bottom: 700,
        };
        let p = |a| place(a, WORK, win).unwrap();
        assert_eq!(p(WindowAction::LeftHalf).right, 960);
        assert_eq!(p(WindowAction::RightHalf).left, 960);
        assert_eq!(p(WindowAction::TopHalf).bottom, 516);
        assert_eq!(p(WindowAction::BottomHalf).top, 516);
        assert_eq!(p(WindowAction::CenterThird).left, 640);
        assert_eq!(p(WindowAction::RightThird).right, 1920);
        let c = p(WindowAction::Center);
        assert_eq!((c.width(), c.height()), (800, 600));
        assert_eq!((c.left, c.top), (560, 216));
        assert!(place(WindowAction::Maximize, WORK, win).is_none());
    }

    #[test]
    fn carrying_to_another_monitor_keeps_the_place() {
        let second = Rect {
            left: 1920,
            top: 0,
            right: 1920 + 2560,
            bottom: 1392,
        };
        let win = Rect {
            left: 0,
            top: 0,
            right: 960,
            bottom: 1032,
        };
        let moved = carry(win, WORK, second);
        assert_eq!(moved.left, 1920);
        assert_eq!(moved.width(), 1280);
        assert_eq!(moved.height(), 1392);
    }

    #[test]
    fn names_parse() {
        for &(name, action, ..) in ACTIONS {
            assert_eq!(WindowAction::parse(&format!("window-{name}")), Some(action));
        }
        assert_eq!(WindowAction::parse("window-nope"), None);
        assert_eq!(WindowAction::parse("left"), None);
    }
}
