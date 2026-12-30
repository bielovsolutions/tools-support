// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! Building blocks used by several screens.

mod charts;
mod controls;
mod page;

pub use charts::{AreaChart, HourBars, WeekBars};
pub use controls::{CopyButton, Dropdown, Icon, Logo, Modal, Segmented, Switch};
pub use page::{PageHead, SectionHead, Shares, Stat, turns};
