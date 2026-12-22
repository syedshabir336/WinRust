//! Native rust-glass rendering hosted off the Win32 UI thread.
//!
//! Finder keeps its existing Win32 window and Shell integration while its
//! presentation moves to rust-glass. A single headless GPU host is kept alive
//! on a worker thread; UI code submits surfaces and receives RGBA frames.

use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc::{SyncSender, TrySendError, sync_channel};
use std::sync::OnceLock;
use std::time::Duration;

use rust_glass::headless::Headless;
use rust_glass::prelude::*;

struct RenderJob {
    width: u32,
    height: u32,
    pixels_per_point: f32,
    light: bool,
    reply: SyncSender<Vec<u8>>,
}

static TX: OnceLock<SyncSender<RenderJob>> = OnceLock::new();
// 0 = not started, 1 = starting, 2 = ready, 3 = GPU unavailable.
static STATE: AtomicU8 = AtomicU8::new(0);

struct FinderSurface {
    light: bool,
}

impl App for FinderSurface {
    fn update(&mut self, ctx: &mut Context, _: &FrameInfo) {
        ctx.theme.dark = !self.light;
        ctx.theme.adaptive = false;
        let base = if self.light { 0xF5F5F7 } else { 0x202023 };
        let screen = ctx.screen;
        ctx.background().fill(screen, Corner::Radius(0.0), Color::hex(base));
        Panel::new("finder-surface", screen)
            .corner(Corner::Radius(12.0))
            .material(Material::THICK)
            .padding(0.0)
            .show(ctx, |_| {});
    }
}

/// Starts the persistent GPU renderer without blocking Finder startup.
pub(crate) fn warm() {
    if STATE.compare_exchange(0, 1, Ordering::AcqRel, Ordering::Acquire).is_err() {
        return;
    }
    let (tx, rx) = sync_channel::<RenderJob>(2);
    std::thread::spawn(move || {
        let Ok(mut host) = Headless::new(1, 1, 1.0) else {
            STATE.store(3, Ordering::Release);
            return;
        };
        host.set_full_redraw(true);
        let mut app = FinderSurface { light: true };
        host.step(&mut app, 1.0 / 60.0, &[]);
        if TX.set(tx).is_err() {
            STATE.store(3, Ordering::Release);
            return;
        }
        STATE.store(2, Ordering::Release);
        while let Ok(job) = rx.recv() {
            host.resize(job.width.max(1), job.height.max(1), job.pixels_per_point);
            app.light = job.light;
            host.step(&mut app, 1.0 / 60.0, &[]);
            let _ = job.reply.send(host.pixels());
        }
    });
}

/// Renders one rust-glass surface. Returned pixels are top-to-bottom RGBA.
/// The short timeout keeps a stalled GPU from freezing Finder's UI thread.
#[allow(dead_code)]
pub(crate) fn render(width: u32, height: u32, pixels_per_point: f32, light: bool) -> Option<Vec<u8>> {
    if STATE.load(Ordering::Acquire) != 2 {
        return None;
    }
    let (reply, result) = sync_channel(1);
    let job = RenderJob { width, height, pixels_per_point, light, reply };
    match TX.get()?.try_send(job) {
        Ok(()) => result.recv_timeout(Duration::from_millis(250)).ok(),
        Err(TrySendError::Full(_)) | Err(TrySendError::Disconnected(_)) => None,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn renderer_starts_only_once() {
        assert_eq!(super::STATE.load(std::sync::atomic::Ordering::Relaxed), 0);
    }
}
