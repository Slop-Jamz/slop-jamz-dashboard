//! The window's size and position: 1920 by 1080 where Windows puts it the first time, afterwards as the user left it.
//! Sizes are of the whole visible window with its title bar, at a screen scale of 100%.
use eframe::egui;
use eframe::wgpu::rwh::{HasWindowHandle, RawWindowHandle};
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, RECT};
use windows::core::BOOL;
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAK, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute, DwmSetWindowAttribute};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{GetWindowRect, IsIconic, IsZoomed, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SetWindowPos};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Place { width: f32, height: f32, maximized: bool, /** Left and top on the screen, in its pixels. */ #[serde(default)] at: Option<(i32, i32)> }
const FIRST: Place = Place { width: 1920.0, height: 1080.0, maximized: false, at: None };

/// The smallest the content gets.
pub const LEAST: [f32; 2] = [740.0, 400.0];

/// How long a size has to stay before it is saved, so dragging an edge doesn't write all the time.
const SETTLED: Duration = Duration::from_millis(500);

/// Notices when the user resizes or moves it.
pub struct Window { handle: Option<HWND>, saved: Option<Place>, seen: Place, since: Instant, /** Frames drawn at full size, while the window is still invisible. */ unseen: Option<u8> }

impl Window {
    /// Gives the window its size while it is still hidden.
    pub fn open(cc: &eframe::CreationContext<'_>, last: Option<Place>) -> Window {
        let handle = match cc.window_handle().map(|h| h.as_raw()) { Ok(RawWindowHandle::Win32(h)) => Some(HWND(h.hwnd.get() as *mut _)), _ => None };
        let size = last.unwrap_or(FIRST);
        if let Some(h) = handle { place(h, size); }
        if size.maximized {
            cc.egui_ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(true));
            if let Some(h) = handle { hide(h, true); }
        }
        Window { handle, saved: None, seen: size, since: Instant::now(), unseen: size.maximized.then_some(0) }
    }

    /// The new size and position, once the user has changed them and let go. Call it every frame.
    pub fn changed(&mut self, ctx: &egui::Context) -> Option<Place> {
        self.reveal(ctx);
        let now = self.now()?;
        // What the window opened with is not the user's choice: a small screen may have shrunk it.
        let saved = *self.saved.get_or_insert(now);
        if now != self.seen { self.seen = now; self.since = Instant::now(); }
        if now == saved { return None; }
        if let Some(rest) = SETTLED.checked_sub(self.since.elapsed()).filter(|r| !r.is_zero()) { ctx.request_repaint_after(rest); return None; }
        self.saved = Some(now);
        self.saved
    }

    /// A window that opens maximized is shown once it is, so it isn't seen jumping from small to large.
    fn reveal(&mut self, ctx: &egui::Context) {
        let (Some(h), Some(frames)) = (self.handle, self.unseen) else { return };
        let frames = if unsafe { IsZoomed(h) }.as_bool() { frames + 1 } else { frames };
        let done = frames > 2 || self.since.elapsed() > Duration::from_secs(2);
        self.unseen = (!done).then_some(frames);
        if done { hide(h, false); } else { ctx.request_repaint(); }
    }

    /// A change that had not settled yet when the window closed.
    pub fn at_exit(&mut self) -> Option<Place> { self.now().filter(|n| self.saved.is_some_and(|s| s != *n)) }

    fn now(&self) -> Option<Place> {
        let h = self.handle?;
        if unsafe { IsIconic(h) }.as_bool() { return None; }
        if unsafe { IsZoomed(h) }.as_bool() { return Some(Place { maximized: true, ..self.seen }); }
        let (_, seen) = rects(h)?;
        let dots = dots(h);
        Some(Place { width: (seen.right - seen.left) as f32 / dots, height: (seen.bottom - seen.top) as f32 / dots, maximized: false, at: Some((seen.left, seen.top)) })
    }
}

/// Screen pixels per unit of size.
fn dots(h: HWND) -> f32 { unsafe { GetDpiForWindow(h) }.max(96) as f32 / 96.0 }

fn hide(h: HWND, yes: bool) {
    let yes = BOOL::from(yes);
    let _ = unsafe { DwmSetWindowAttribute(h, DWMWA_CLOAK, &raw const yes as *const _, size_of::<BOOL>() as u32) };
}

/// The window with and without its invisible edges.
fn rects(h: HWND) -> Option<(RECT, RECT)> {
    let (mut whole, mut seen) = (RECT::default(), RECT::default());
    unsafe {
        GetWindowRect(h, &mut whole).ok()?;
        DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &raw mut seen as *mut _, size_of::<RECT>() as u32).ok()?;
    }
    Some((whole, seen))
}

fn place(h: HWND, size: Place) {
    // First to its screen, as that decides the scale and the space there is.
    if let (Some((x, y)), Some((whole, seen))) = (size.at, rects(h)) {
        let _ = unsafe { SetWindowPos(h, None, x.saturating_add(whole.left - seen.left), y.saturating_add(whole.top - seen.top), 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) };
    }
    let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let Some((whole, seen)) = rects(h) else { return };
    if !unsafe { GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut m) }.as_bool() { return; }
    let r = fit(size, dots(h), (seen.left, seen.top), m.rcWork);
    let (left, top) = (whole.left - seen.left, whole.top - seen.top);
    let (right, bottom) = (whole.right - seen.right, whole.bottom - seen.bottom);
    let _ = unsafe { SetWindowPos(h, None, r.left + left, r.top + top, r.right - r.left + right - left, r.bottom - r.top + bottom - top, SWP_NOZORDER | SWP_NOACTIVATE) };
}

/// Where a window of this size goes: near `at`, but never larger than the screen without its taskbar, nor partly outside it.
fn fit(size: Place, dots: f32, at: (i32, i32), screen: RECT) -> RECT {
    let along = |wanted: f32, at: i32, from: i32, to: i32| {
        let long = ((wanted * dots).round() as i32).clamp(1, (to - from).max(1));
        let start = at.min(to - long).max(from);
        (start, start + long)
    };
    let (left, right) = along(size.width.max(LEAST[0]), at.0, screen.left, screen.right);
    let (top, bottom) = along(size.height.max(LEAST[1]), at.1, screen.top, screen.bottom);
    RECT { left, top, right, bottom }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn screen(w: i32, h: i32) -> RECT { RECT { left: 0, top: 0, right: w, bottom: h } }
    fn r(left: i32, top: i32, w: i32, h: i32) -> RECT { RECT { left, top, right: left + w, bottom: top + h } }

    #[test]
    fn first_size_fits_every_screen() {
        assert_eq!(fit(FIRST, 1.0, (26, 26), screen(3440, 1400)), r(26, 26, 1920, 1080)); // where Windows put it
        assert_eq!(fit(FIRST, 1.0, (200, 200), screen(2560, 1400)), r(200, 200, 1920, 1080));
        assert_eq!(fit(FIRST, 1.0, (700, 400), screen(2560, 1400)), r(640, 320, 1920, 1080)); // moved in
        assert_eq!(fit(FIRST, 1.0, (26, 26), screen(1920, 1032)), r(0, 0, 1920, 1032)); // above the taskbar
        assert_eq!(fit(FIRST, 1.0, (26, 26), screen(1366, 728)), r(0, 0, 1366, 728));
        assert_eq!(fit(FIRST, 1.5, (26, 26), screen(3840, 2088)), r(26, 26, 2880, 1620)); // 4K at 150%
        // A second screen on the left, with its taskbar at the top.
        assert_eq!(fit(FIRST, 1.0, (-900, 10), RECT { left: -2560, top: 40, right: 0, bottom: 1440 }), r(-1920, 40, 1920, 1080));
    }

    #[test]
    fn broken_sizes_are_harmless() {
        for bad in [0.0, -5.0, f32::NAN, f32::INFINITY, 1e30] {
            let w = fit(Place { width: bad, height: bad, maximized: false, at: None }, 1.0, (26, 26), screen(1920, 1032));
            assert!(w.left >= 0 && w.top >= 0 && w.right >= w.left + 740 && w.right <= 1920 && w.bottom >= w.top + 400 && w.bottom <= 1032);
        }
    }

    #[test]
    fn sizes_survive_every_screen_scale() {
        for dots in [1.0f32, 1.25, 1.5, 1.75, 2.0] {
            for px in 740..3000 { assert_eq!((px as f32 / dots * dots).round() as i32, px); }
        }
    }
}
