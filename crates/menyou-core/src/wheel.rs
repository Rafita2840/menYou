//! Turning mouse wheel and touchpad scrolling into whole steps.
//!
//! A wheel notch is 120; touchpads and smooth wheels send smaller amounts, which
//! add up until they make a step.

/// One notch of a mouse wheel.
pub const NOTCH: i32 = 120;

/// Scrolling not yet turned into steps.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Wheel {
    left: i32,
}

impl Wheel {
    /// Adds `delta` (as Windows gives it: positive away from the user) and returns
    /// the whole steps it completes, positive for "next" (scrolling down).
    pub fn add(&mut self, delta: i32) -> i32 {
        // A change of direction starts afresh, so a step never needs undoing first.
        if self.left != 0 && self.left.signum() != delta.signum() {
            self.left = 0;
        }
        self.left += delta;
        let steps = self.left / NOTCH;
        self.left -= steps * NOTCH;
        -steps
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notches_are_steps() {
        let mut w = Wheel::default();
        assert_eq!(w.add(-120), 1);
        assert_eq!(w.add(120), -1);
        assert_eq!(w.add(-240), 2);
    }

    #[test]
    fn small_amounts_add_up() {
        let mut w = Wheel::default();
        assert_eq!(w.add(-40), 0);
        assert_eq!(w.add(-40), 0);
        assert_eq!(w.add(-40), 1);
        assert_eq!(w.add(-40), 0);
    }

    #[test]
    fn a_new_direction_starts_afresh() {
        let mut w = Wheel::default();
        assert_eq!(w.add(-100), 0);
        assert_eq!(w.add(60), 0);
        assert_eq!(w.add(60), -1);
    }
}
