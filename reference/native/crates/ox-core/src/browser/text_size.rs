// SPDX-License-Identifier: AGPL-3.0-only
//! Text size: the app's own zoom, independent of desktop scaling.
//!
//! Ports `crates/ox-app/src/text_size.rs` (VIEW-043, VIEW-044).

use crate::settings::{DEFAULT_TEXT_SIZE, TEXT_SIZES};

/// Supported text sizes, in percent.
const LEVELS: [u32; 8] = TEXT_SIZES;

/// The position of the default size, 100%, in [`LEVELS`].
const DEFAULT_LEVEL: usize = level_of(DEFAULT_TEXT_SIZE);

const fn level_of(percent: u32) -> usize {
    let mut level = 0;
    while level < LEVELS.len() {
        if LEVELS[level] == percent {
            return level;
        }
        level += 1;
    }
    panic!("the default text size is one of the levels");
}

/// A supported text size: always one of the levels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSize {
    level: usize,
}

impl TextSize {
    /// 100%: the size a new installation starts at and Ctrl+0 returns to.
    pub const DEFAULT: TextSize = TextSize { level: DEFAULT_LEVEL };

    /// The size for a saved `percent`, or [`Self::DEFAULT`] when unsupported.
    pub fn from_percent(percent: u32) -> Self {
        let level = LEVELS.iter().position(|listed| *listed == percent);
        level.map_or(Self::DEFAULT, |level| Self { level })
    }

    /// The size in percent, as the settings file stores it.
    pub fn percent(self) -> u32 {
        LEVELS[self.level]
    }

    /// The size `levels` levels larger (smaller when negative), clamped to bounds.
    pub fn moved_by(self, levels: isize) -> TextSize {
        let largest = LEVELS.len() - 1;
        let level = self.level.saturating_add_signed(levels).min(largest);
        TextSize { level }
    }

    /// How many levels `self` is above `other` (negative when below).
    pub fn levels_above(self, other: TextSize) -> isize {
        let level = |size: TextSize| isize::try_from(size.level).unwrap_or_default();
        level(self) - level(other)
    }

    /// Every supported size, smallest first.
    pub fn all() -> impl Iterator<Item = TextSize> {
        (0..LEVELS.len()).map(|level| TextSize { level })
    }
}

impl Default for TextSize {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// A text-size keyboard or menu command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// One level larger.
    Increase,
    /// One level smaller.
    Decrease,
    /// Back to 100%.
    Reset,
}

impl Step {
    /// Every command, in menu order.
    pub const ALL: [Step; 3] = [Step::Increase, Step::Decrease, Step::Reset];

    /// The size after this step from `size`.
    pub fn apply(self, size: TextSize) -> TextSize {
        let largest = LEVELS.len() - 1;
        let level = match self {
            Step::Increase => (size.level + 1).min(largest),
            Step::Decrease => size.level.saturating_sub(1),
            Step::Reset => DEFAULT_LEVEL,
        };
        TextSize { level }
    }

    /// The window action that performs the step.
    pub const fn action_name(self) -> &'static str {
        match self {
            Step::Increase => "text-larger",
            Step::Decrease => "text-smaller",
            Step::Reset => "text-reset",
        }
    }

    /// Key names that perform the step with Ctrl held.
    pub const fn keys(self) -> &'static [&'static str] {
        match self {
            Step::Increase => &["plus", "equal"],
            Step::Decrease => &["minus", "underscore", "KP_Subtract"],
            Step::Reset => &["0", "KP_0", "KP_Insert"],
        }
    }

    /// Accelerator strings for [`Self::keys`].
    pub fn accelerators(self) -> Vec<String> {
        self.keys().iter().map(|key| format!("<Primary>{key}")).collect()
    }
}

/// Layout sizes derived from the text size, in pixels at scale 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Metrics {
    /// Font scale factor (1.0 at 100%).
    pub scale: f64,
    /// Height of a details-view row.
    pub detail_row: i32,
    /// Height of an icon-view cell.
    pub grid_row: i32,
    /// Width of an icon-view cell.
    pub grid_width: i32,
}

/// Rounds a layout measure up to whole pixels.
#[expect(clippy::cast_possible_truncation, reason = "layout measures are small")]
pub fn ceil_pixels(value: f64) -> i32 {
    value.ceil() as i32
}

/// The layout metrics at `size`.
pub fn metrics(size: TextSize) -> Metrics {
    let scale = f64::from(size.percent()) / 100.0;
    let detail_row = ceil_pixels(24.0 * scale + 8.0).max(32);
    let grid_growth = ceil_pixels((scale - 1.0) * 46.0).max(0);
    let grid_width = ceil_pixels(90.0 * scale + 45.0).max(135);
    Metrics {
        scale,
        detail_row,
        grid_row: 130 + grid_growth,
        grid_width,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn size(percent: u32) -> TextSize {
        TextSize::from_percent(percent)
    }

    fn step_for(key: &str) -> Option<Step> {
        Step::ALL.into_iter().find(|step| step.keys().contains(&key))
    }

    /// parity: VIEW-044
    #[test]
    fn supported_levels_are_kept() {
        for percent in LEVELS {
            assert_eq!(size(percent).percent(), percent);
        }
    }

    /// parity: VIEW-044
    #[test]
    fn other_values_fall_back_to_the_default() {
        for percent in [0, 99, 126, 1000, u32::MAX] {
            assert_eq!(TextSize::from_percent(percent).percent(), 100, "{percent}");
        }
    }

    /// parity: VIEW-044
    #[test]
    fn every_level_is_listed_once_smallest_first() {
        let percents: Vec<u32> = TextSize::all().map(TextSize::percent).collect();
        assert_eq!(percents, [80, 90, 100, 110, 125, 150, 175, 200]);
        assert_eq!(TextSize::DEFAULT.percent(), 100);
        assert_eq!(TextSize::default(), TextSize::DEFAULT);
    }

    /// parity: VIEW-043
    #[test]
    fn control_plus_minus_and_zero_are_recognised() {
        for key in ["plus", "equal"] {
            assert_eq!(step_for(key), Some(Step::Increase), "{key}");
        }
        for key in ["minus", "underscore"] {
            assert_eq!(step_for(key), Some(Step::Decrease), "{key}");
        }
        assert_eq!(step_for("0"), Some(Step::Reset));
    }

    /// parity: VIEW-043
    #[test]
    fn keypad_keys_are_recognised() {
        assert_eq!(step_for("KP_Add"), None);
        assert_eq!(step_for("KP_Subtract"), Some(Step::Decrease));
        assert_eq!(step_for("KP_0"), Some(Step::Reset));
        assert_eq!(step_for("KP_Insert"), Some(Step::Reset));
    }

    /// parity: VIEW-043
    #[test]
    fn other_shortcuts_are_not_captured() {
        assert_eq!(step_for("c"), None);
    }

    /// parity: VIEW-043
    #[test]
    fn every_accelerator_holds_ctrl_and_menus_show_ctrl_plus_first() {
        for step in Step::ALL {
            let accelerators = step.accelerators();
            assert_eq!(accelerators.len(), step.keys().len());
            assert!(accelerators
                .iter()
                .all(|accelerator| accelerator.starts_with("<Primary>")));
        }
        assert_eq!(Step::Increase.accelerators()[0], "<Primary>plus");
    }

    /// parity: VIEW-044
    #[test]
    fn stepping_is_bounded() {
        assert_eq!(Step::Decrease.apply(size(80)).percent(), 80);
        assert_eq!(Step::Increase.apply(size(200)).percent(), 200);
        assert_eq!(Step::Increase.apply(size(100)).percent(), 110);
        assert_eq!(Step::Decrease.apply(size(150)).percent(), 125);
        assert_eq!(Step::Reset.apply(size(175)).percent(), 100);
    }

    /// parity: VIEW-044
    #[test]
    fn a_size_that_is_not_a_level_steps_from_the_default() {
        assert_eq!(Step::Increase.apply(TextSize::from_percent(101)).percent(), 110);
        assert_eq!(Step::Decrease.apply(TextSize::from_percent(0)).percent(), 90);
    }

    /// parity: VIEW-044
    #[test]
    fn default_metrics_are_unchanged() {
        let expected = Metrics {
            scale: 1.0,
            detail_row: 32,
            grid_row: 130,
            grid_width: 135,
        };
        assert_eq!(metrics(size(100)), expected);
    }

    /// parity: VIEW-044
    #[test]
    fn large_text_keeps_row_clearance() {
        for percent in LEVELS {
            let sized = metrics(size(percent));
            let line_height = 12.0 * sized.scale * 1.45;
            assert!(f64::from(sized.detail_row) >= line_height, "{percent}");
            assert!(sized.grid_row >= 130);
            assert!(sized.grid_width >= 135);
        }
    }
}
