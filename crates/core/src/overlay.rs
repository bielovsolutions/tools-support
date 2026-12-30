// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! Windows drawn over other programs: the ticket counter and the user's own notes and pictures.

use serde::{Deserialize, Serialize};

/// Smallest background opacity that keeps text readable over a bright scene.
pub const MIN_OPACITY: u8 = 40;
pub const MAX_IMAGE_BYTES: u64 = 5 * 1024 * 1024;
/// Each overlay is a window of its own.
pub const MAX_OVERLAYS: usize = 30;
const MAX_NAME: usize = 60;
const MAX_TEXT: usize = 1000;
pub const IMAGE_EXTENSIONS: [&str; 3] = ["png", "jpg", "jpeg"];

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Anchor {
    TopLeft,
    TopCenter,
    #[default]
    TopRight,
    BottomLeft,
    BottomCenter,
    BottomRight,
}

impl Anchor {
    pub const ALL: [Self; 6] = [
        Self::TopLeft,
        Self::TopCenter,
        Self::TopRight,
        Self::BottomLeft,
        Self::BottomCenter,
        Self::BottomRight,
    ];
}

/// Where an overlay sits: snapped to an edge, or wherever the user dragged it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Position {
    Anchor(Anchor),
    /// Top left corner, in screen pixels.
    At {
        x: i32,
        y: i32,
    },
}

impl Default for Position {
    fn default() -> Self {
        Self::Anchor(Anchor::default())
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SizeStep {
    Small,
    #[default]
    Medium,
    Large,
}

impl SizeStep {
    pub const fn percent(self) -> u16 {
        match self {
            Self::Small => 85,
            Self::Medium => 100,
            Self::Large => 125,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum CounterStyle {
    Compact,
    Standard,
    #[default]
    Detailed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CounterOverlay {
    pub enabled: bool,
    /// Saved as `view`: files from before the default became `Detailed` carry
    /// `style`, which is now ignored.
    #[serde(rename = "view")]
    pub style: CounterStyle,
    pub position: Position,
    pub size: SizeStep,
    /// Background opacity in percent, see [`MIN_OPACITY`].
    pub opacity: u8,
    /// Show the time left during the last hour of the day.
    pub countdown: bool,
}

impl Default for CounterOverlay {
    fn default() -> Self {
        Self {
            enabled: true,
            style: CounterStyle::default(),
            position: Position::default(),
            size: SizeStep::default(),
            opacity: 90,
            countdown: true,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Background {
    #[default]
    Standard,
    Translucent,
    None,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Content {
    Text {
        text: String,
        size: SizeStep,
    },
    /// `file` is a name inside the app's `overlays` folder, never a full path.
    Image {
        file: String,
        scale: u16,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Overlay {
    pub id: u32,
    pub name: String,
    pub enabled: bool,
    pub content: Content,
    #[serde(default)]
    pub background: Background,
    #[serde(default)]
    pub position: Position,
    pub opacity: u8,
}

impl Overlay {
    pub fn new_text(id: u32, name: String) -> Self {
        Self {
            id,
            name,
            enabled: true,
            content: Content::Text {
                text: String::new(),
                size: SizeStep::default(),
            },
            background: Background::default(),
            position: Position::Anchor(Anchor::TopLeft),
            opacity: 90,
        }
    }

    /// Brings values from a hand-edited or imported file back into range.
    pub fn sanitize(&mut self) {
        self.opacity = self.opacity.clamp(MIN_OPACITY, 100);
        truncate(&mut self.name, MAX_NAME);
        if let Content::Text { text, .. } = &mut self.content {
            truncate(text, MAX_TEXT);
        }
        if let Content::Image { file, scale } = &mut self.content {
            *scale = (*scale).clamp(25, 400);
            if !is_plain_file_name(file) {
                file.clear();
            }
        }
    }
}

fn truncate(text: &mut String, limit: usize) {
    if let Some((end, _)) = text.char_indices().nth(limit) {
        text.truncate(end);
    }
}

/// Sanitizes a whole list: a bounded number of overlays, each with its own id.
pub fn sanitize_all(overlays: &mut Vec<Overlay>) {
    overlays.truncate(MAX_OVERLAYS);
    let mut seen = std::collections::HashSet::new();
    let mut free = overlays.iter().map(|o| o.id).max().unwrap_or(0);
    for overlay in overlays.iter_mut() {
        overlay.sanitize();
        // Two overlays with one id would fight over one window.
        if !seen.insert(overlay.id) {
            free = free.wrapping_add(1);
            overlay.id = free;
            seen.insert(free);
        }
    }
}

/// A screen or a window rectangle, in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Area {
    /// Enough of a window at this corner would be seen to grab it again.
    fn holds(&self, x: i32, y: i32, width: i32) -> bool {
        const GRIP: i32 = 24;
        x.saturating_add(width) >= self.x + GRIP
            && x <= self.x + self.width - GRIP
            && y >= self.y
            && y <= self.y + self.height - GRIP
    }
}

/// Top left corners for windows of the given sizes, in the order given.
/// Windows snapped to one place stack away from the edge instead of covering
/// each other. A dragged window keeps its spot unless no screen shows it any
/// more (a monitor was unplugged), then it goes to the default place.
pub fn arrange(
    primary: Area,
    screens: &[Area],
    margin: i32,
    gap: i32,
    windows: &[(Position, (i32, i32))],
) -> Vec<(i32, i32)> {
    // Height already taken at each anchor.
    let mut taken = [0; Anchor::ALL.len()];
    windows
        .iter()
        .map(|&(position, (width, height))| {
            let anchor = match position {
                Position::At { x, y } if screens.iter().any(|s| s.holds(x, y, width)) => return (x, y),
                Position::At { .. } => Anchor::default(),
                Position::Anchor(anchor) => anchor,
            };
            let slot = Anchor::ALL.iter().position(|a| *a == anchor).unwrap_or(0);
            let offset = margin + taken[slot];
            taken[slot] += height + gap;
            let left = primary.x + margin;
            let right = primary.x + primary.width - width - margin;
            let center = primary.x + (primary.width - width) / 2;
            let top = primary.y + offset;
            let bottom = primary.y + primary.height - height - offset;
            match anchor {
                Anchor::TopLeft => (left, top),
                Anchor::TopCenter => (center, top),
                Anchor::TopRight => (right, top),
                Anchor::BottomLeft => (left, bottom),
                Anchor::BottomCenter => (center, bottom),
                Anchor::BottomRight => (right, bottom),
            }
        })
        .collect()
}

/// True for a bare file name, so an imported backup cannot point outside the app folder.
pub fn is_plain_file_name(name: &str) -> bool {
    !name.is_empty() && name != "." && name != ".." && !name.contains(['/', '\\', ':'])
}

pub fn next_id(overlays: &[Overlay]) -> u32 {
    overlays
        .iter()
        .map(|o| o.id)
        .max()
        .map_or(1, |id| id.saturating_add(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imported_image_cannot_escape_the_folder() {
        let mut overlay = Overlay::new_text(1, "x".into());
        overlay.opacity = 0;
        overlay.content = Content::Image {
            file: "..\\..\\secret.png".into(),
            scale: 100,
        };
        overlay.sanitize();
        assert_eq!(overlay.opacity, MIN_OPACITY);
        assert!(matches!(overlay.content, Content::Image { ref file, .. } if file.is_empty()));
    }

    #[test]
    fn windows_sharing_a_corner_stack_and_lost_ones_come_back() {
        let screen = Area {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        };
        let top_left = Position::Anchor(Anchor::TopLeft);
        let bottom_right = Position::Anchor(Anchor::BottomRight);
        let spots = arrange(
            screen,
            &[screen],
            24,
            12,
            &[
                (top_left, (200, 100)),
                (top_left, (200, 50)),
                (bottom_right, (100, 40)),
                (bottom_right, (100, 40)),
                (Position::At { x: 500, y: 600 }, (200, 100)),
                (Position::At { x: 4000, y: 600 }, (200, 100)),
            ],
        );
        assert_eq!(
            spots,
            [
                (24, 24),
                (24, 136),
                (1796, 1016),
                (1796, 964),
                (500, 600),
                (1696, 24)
            ]
        );
    }
}
