// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! Sizes the main window for the screen it is on.

use tauri::{LogicalSize, PhysicalPosition, WebviewWindow};

/// The size the pages are drawn for.
const FULL: (f64, f64) = (1280.0, 800.0);
/// The smallest size they still work at, with scrolling.
const LEAST: (f64, f64) = (1040.0, 640.0);

/// Window size in logical pixels and page zoom for a work area of this size. A
/// smaller screen gets a smaller window; only below [`LEAST`] is the whole
/// picture scaled down.
fn size_for(work: (f64, f64)) -> ((f64, f64), f64) {
    let zoom = (work.0 / LEAST.0).min(work.1 / LEAST.1).min(1.0);
    let side = |full: f64, room: f64| (full.min(room / zoom) * zoom).floor();
    ((side(FULL.0, work.0), side(FULL.1, work.1)), zoom)
}

/// Best effort: on a failure the window keeps the size it has.
pub fn apply(window: &WebviewWindow) {
    let Ok(Some(monitor)) = window.current_monitor() else {
        return;
    };
    let scale = monitor.scale_factor();
    // Without the taskbar.
    let work = monitor.work_area();
    let (size, zoom) = size_for((
        f64::from(work.size.width) / scale,
        f64::from(work.size.height) / scale,
    ));
    let wanted = LogicalSize::new(size.0, size.1).to_physical::<u32>(scale);
    // A window that already fits stays where the user put it.
    if window.inner_size().ok() == Some(wanted) {
        return;
    }
    let spare = |room: u32, used: u32| (room.saturating_sub(used) / 2) as i32;
    let at = PhysicalPosition::new(
        work.position.x + spare(work.size.width, wanted.width),
        work.position.y + spare(work.size.height, wanted.height),
    );
    let done = window
        .set_size(wanted)
        .and_then(|()| window.set_zoom(zoom))
        .and_then(|()| window.set_position(at));
    if let Err(error) = done {
        eprintln!("window size: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fits_common_laptop_screens() {
        // 1920×1080 at 100%.
        assert_eq!(size_for((1920.0, 1032.0)), ((1280.0, 800.0), 1.0));
        // 1366×768: shorter, not scaled.
        assert_eq!(size_for((1366.0, 728.0)), ((1280.0, 728.0), 1.0));
        // 1920×1080 at 150%.
        assert_eq!(size_for((1280.0, 672.0)), ((1280.0, 672.0), 1.0));
        // 1366×768 at 125%: scaled down, never past the screen.
        let (size, zoom) = size_for((1093.0, 576.0));
        assert!(zoom < 1.0 && size.0 <= 1093.0 && size.1 <= 576.0);
    }
}
