// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! User preferences. New fields get defaults, so old files keep loading.

use crate::i18n::Language;
use crate::keys;
use crate::overlay::{CounterOverlay, MIN_OPACITY};
use crate::trigger::{Contacts, Gender, Priority};
use serde::{Deserialize, Serialize};

/// A key combination such as F6 or Alt+Z. `key` is a Windows virtual key code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hotkey {
    pub key: u32,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
}

impl Hotkey {
    pub const fn plain(key: u32) -> Self {
        Self {
            key,
            ctrl: false,
            alt: false,
            shift: false,
        }
    }
}

const MAX_CONTACT: usize = 64;
/// Raised when the first run changes enough to be shown again.
pub const GUIDE_VERSION: u8 = 2;

const VK_F6: u32 = 0x75;
const VK_F7: u32 = 0x76;
const VK_Z: u32 = 0x5A;

/// `None` means the action has no key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Hotkeys {
    pub ticket_add: Option<Hotkey>,
    pub ticket_remove: Option<Hotkey>,
    pub menu_key: Option<Hotkey>,
}

impl Default for Hotkeys {
    fn default() -> Self {
        Self {
            ticket_add: Some(Hotkey::plain(VK_F6)),
            ticket_remove: Some(Hotkey::plain(VK_F7)),
            menu_key: Some(Hotkey {
                alt: true,
                ..Hotkey::plain(VK_Z)
            }),
        }
    }
}

/// One window of the quick menu. Sizes are in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MenuPane {
    pub open: bool,
    pub x: i32,
    pub y: i32,
    pub width: u16,
    pub height: u16,
    pub collapsed: bool,
    /// Stays on screen after the menu closes.
    pub pinned: bool,
    /// Has a spot on screen. Until then the menu chooses one.
    #[serde(default)]
    pub placed: bool,
}

impl MenuPane {
    const fn at(open: bool, x: i32, y: i32, width: u16, height: u16) -> Self {
        Self {
            open,
            x,
            y,
            width,
            height,
            collapsed: false,
            pinned: false,
            placed: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MenuLayout {
    /// Percent: 75, 100 or 125.
    pub scale: u16,
    pub tickets: MenuPane,
    pub triggers: MenuPane,
    pub rules: MenuPane,
    pub overlays: MenuPane,
}

/// Room for the toolbar above the panes, and the space between and around them.
const PANES_TOP: i32 = 104;
const PANES_GAP: i32 = 16;
const MIN_PANE_HEIGHT: u16 = 240;

impl MenuLayout {
    /// Gives every open pane without a spot one that fits this screen (logical
    /// pixels). Panes that already have one stay put. Returns whether anything
    /// changed.
    pub fn place_new_panes(&mut self, screen: (i32, i32)) -> bool {
        let scale = f64::from(self.scale) / 100.0;
        let scaled = |v: u16| (f64::from(v) * scale).round() as i32;
        // Only the lists can be made shorter.
        let mut panes = [
            (&mut self.tickets, false),
            (&mut self.triggers, true),
            (&mut self.rules, true),
            (&mut self.overlays, false),
        ];
        let waiting: Vec<usize> = (0..panes.len())
            .filter(|&i| panes[i].0.open && !panes[i].0.placed)
            .collect();
        if waiting.is_empty() {
            return false;
        }
        let (screen_width, screen_height) = screen;
        let limit = screen_width - 2 * PANES_GAP;
        let nothing_placed = !panes.iter().any(|(p, _)| p.open && p.placed);
        if nothing_placed {
            // Centred rows, as many panes in each as fit.
            let mut rows: Vec<(Vec<usize>, i32)> = Vec::new();
            for &i in &waiting {
                let width = scaled(panes[i].0.width);
                match rows.last_mut() {
                    Some((row, used)) if *used + PANES_GAP + width <= limit => {
                        row.push(i);
                        *used += PANES_GAP + width;
                    }
                    _ => rows.push((vec![i], width)),
                }
            }
            let mut y = PANES_TOP;
            for (row, used) in rows {
                let mut x = ((screen_width - used) / 2).max(0);
                let mut tallest = 0;
                for i in row {
                    let pane = &mut *panes[i].0;
                    (pane.x, pane.y) = (x, y.min(screen_height - 80).max(0));
                    x += scaled(pane.width) + PANES_GAP;
                    tallest = tallest.max(scaled(pane.height));
                }
                y += tallest + PANES_GAP;
            }
        } else {
            for (step, &i) in waiting.iter().enumerate() {
                let others = || {
                    panes
                        .iter()
                        .filter(|(p, _)| p.open && p.placed)
                        .map(|(p, _)| &**p)
                };
                let width = scaled(panes[i].0.width);
                let right = others().map(|p| p.x + scaled(p.width)).max().unwrap_or(0) + PANES_GAP;
                let left = others().map(|p| p.x).min().unwrap_or(0) - PANES_GAP - width;
                let spot = if right + width <= screen_width - PANES_GAP {
                    (right, PANES_TOP)
                } else if left >= PANES_GAP {
                    (left, PANES_TOP)
                } else {
                    // No free column: a cascade keeps every header visible.
                    let shift = 40 * (step as i32 + 1);
                    (PANES_GAP + shift, PANES_TOP + shift)
                };
                let pane = &mut *panes[i].0;
                (pane.x, pane.y) = spot;
                pane.placed = true;
            }
        }
        for i in waiting {
            let (pane, can_shrink) = &mut panes[i];
            pane.placed = true;
            if *can_shrink {
                let room = (f64::from(screen_height - pane.y - PANES_GAP) / scale) as i32;
                let room = u16::try_from(room).unwrap_or(0).max(MIN_PANE_HEIGHT);
                pane.height = pane.height.min(room);
            }
        }
        true
    }

    /// Some window stays after the menu closes.
    pub fn has_pinned(&self) -> bool {
        [self.tickets, self.triggers, self.rules, self.overlays]
            .iter()
            .any(|pane| pane.open && pane.pinned)
    }
}

impl Default for MenuLayout {
    fn default() -> Self {
        Self {
            scale: 100,
            tickets: MenuPane::at(true, 440, 184, 320, 287),
            triggers: MenuPane::at(true, 800, 184, 480, 534),
            rules: MenuPane::at(false, 520, 184, 520, 471),
            overlays: MenuPane::at(false, 1064, 184, 300, 318),
        }
    }
}

/// Sidebar pages the user may hide. Home and Settings are always shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Page {
    Overlays,
    Binds,
    Triggers,
    Tickets,
    Faq,
    Documentation,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub language: Language,
    pub base_triggers: bool,
    pub custom_triggers: bool,
    /// Fire a trigger without waiting for a space.
    pub instant_triggers: bool,
    pub priority: Priority,
    pub gender: Gender,
    pub contacts: Contacts,
    pub hotkeys: Hotkeys,
    pub counter: CounterOverlay,
    pub menu: MenuLayout,
    pub hidden_pages: Vec<Page>,
    pub sidebar_collapsed: bool,
    /// Version of the first run screens that was completed; 0 for none.
    pub guide: u8,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: Language::default(),
            base_triggers: true,
            custom_triggers: true,
            instant_triggers: false,
            priority: Priority::default(),
            gender: Gender::default(),
            contacts: Contacts::default(),
            hotkeys: Hotkeys::default(),
            counter: CounterOverlay::default(),
            menu: MenuLayout::default(),
            hidden_pages: Vec::new(),
            sidebar_collapsed: false,
            guide: 0,
        }
    }
}

impl Settings {
    /// Brings values from a hand-edited or imported file back into range.
    pub fn sanitize(&mut self) {
        self.counter.opacity = self.counter.opacity.clamp(MIN_OPACITY, 100);
        let contacts = &mut self.contacts;
        for value in [&mut contacts.name, &mut contacts.contact, &mut contacts.lead] {
            *value = value
                .chars()
                .filter(|c| !c.is_control())
                .take(MAX_CONTACT)
                .collect();
        }
        // A code no key has would swallow nothing anyone can name.
        let hotkeys = &mut self.hotkeys;
        for slot in [
            &mut hotkeys.ticket_add,
            &mut hotkeys.ticket_remove,
            &mut hotkeys.menu_key,
        ] {
            *slot = slot.filter(|h| keys::is_bindable(h.key));
        }
        if ![75, 100, 125].contains(&self.menu.scale) {
            self.menu.scale = 100;
        }
        let menu = &mut self.menu;
        for pane in [
            &mut menu.tickets,
            &mut menu.triggers,
            &mut menu.rules,
            &mut menu.overlays,
        ] {
            pane.x = pane.x.clamp(-10_000, 10_000);
            pane.y = pane.y.clamp(-10_000, 10_000);
            pane.width = pane.width.clamp(280, 900);
            pane.height = pane.height.clamp(200, 900);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_panes_fit_the_screen_and_leave_placed_ones_alone() {
        let mut menu = MenuLayout::default();
        assert!(menu.place_new_panes((1920, 1080)));
        // Tickets and triggers, side by side in the middle.
        assert_eq!((menu.tickets.x, menu.triggers.x, menu.tickets.y), (552, 888, 104));
        assert!(!menu.place_new_panes((1920, 1080)));

        menu.rules.open = true;
        assert!(menu.place_new_panes((1920, 1080)));
        assert_eq!((menu.rules.x, menu.triggers.x), (1384, 888));

        let mut small = MenuLayout::default();
        small.place_new_panes((1093, 614));
        assert_eq!(small.triggers.height, 494);
        assert!(small.tickets.x >= 0 && small.triggers.x + 480 <= 1093);
    }

    #[test]
    fn out_of_range_values_are_repaired_and_defaults_stay() {
        let mut settings = Settings::default();
        settings.sanitize();
        assert_eq!(settings, Settings::default());

        settings.counter.opacity = 0;
        settings.menu.scale = 0;
        settings.menu.triggers.width = u16::MAX;
        settings.hotkeys.ticket_add = Some(Hotkey::plain(9999));
        settings.contacts.name = format!("nick\n{}", "x".repeat(100));
        settings.sanitize();
        assert_eq!(settings.counter.opacity, MIN_OPACITY);
        assert_eq!((settings.menu.scale, settings.menu.triggers.width), (100, 900));
        assert_eq!(settings.hotkeys.ticket_add, None);
        assert_eq!(settings.contacts.name.chars().count(), MAX_CONTACT);
        assert!(!settings.contacts.name.contains('\n'));
    }
}
