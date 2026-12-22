//! Native rust-glass rendering hosted off the Win32 UI thread.
//!
//! Finder keeps its existing Win32 window and Shell integration while its
//! presentation moves to rust-glass. A single headless GPU host is kept alive
//! on a worker thread; UI code submits surfaces and receives RGBA frames.

use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc::{SyncSender, TrySendError, sync_channel};
use std::sync::{Mutex, OnceLock};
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
struct CachedFrame { width: u32, height: u32, light: bool, pixels: Vec<u8> }
static FRAME: OnceLock<Mutex<Vec<CachedFrame>>> = OnceLock::new();
const MAX_SURFACE_BYTES: usize = 64 * 1024 * 1024;
const MAX_CACHED_FRAMES: usize = 8;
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
            let pixels = host.pixels();
            if pixels.len() <= MAX_SURFACE_BYTES {
                if let Ok(mut frames) = FRAME.get_or_init(|| Mutex::new(Vec::new())).lock() {
                    let (width, height) = (job.width.max(1), job.height.max(1));
                    if let Some(frame) = frames.iter_mut().find(|f| f.width == width && f.height == height && f.light == job.light) {
                        frame.pixels.clone_from(&pixels);
                    } else {
                        // Bound both frame count and aggregate bytes: high-DPI windows can
                        // make even a small number of cached surfaces unexpectedly large.
                        let mut cached_bytes: usize = frames.iter().map(|f| f.pixels.len()).sum();
                        while !frames.is_empty() && (frames.len() >= MAX_CACHED_FRAMES || cached_bytes + pixels.len() > MAX_SURFACE_BYTES) {
                            cached_bytes -= frames.remove(0).pixels.len();
                        }
                        frames.push(CachedFrame { width, height, light: job.light, pixels: pixels.clone() });
                    }
                }
            }
            let _ = job.reply.send(pixels);
        }
    });
}


/// Queues a surface render without waiting for the GPU. The most recent frame is
/// published by the worker and consumed by the Win32 paint path on a later pass.
pub(crate) fn request(width: u32, height: u32, pixels_per_point: f32, light: bool) {
    if STATE.load(Ordering::Acquire) != 2 || width == 0 || height == 0
        || (width as usize).checked_mul(height as usize).and_then(|n| n.checked_mul(4)).is_none_or(|n| n > MAX_SURFACE_BYTES) { return; }
    let (reply, _result) = sync_channel(1);
    let job = RenderJob { width, height, pixels_per_point, light, reply };
    if let Some(tx) = TX.get() { let _ = tx.try_send(job); }
}

fn cached_frame(width: u32, height: u32, light: bool) -> Option<Vec<u8>> {
    let frames = FRAME.get()?.lock().ok()?;
    frames.iter().find(|frame| frame.width == width && frame.height == height && frame.light == light).map(|frame| frame.pixels.clone())
}

/// Draws the latest matching RGBA frame into a Win32 HDC. Rendering itself is
/// only queued here; this function never waits for the GPU.
pub(crate) unsafe fn paint(dc: windows_sys::Win32::Graphics::Gdi::HDC, width: u32, height: u32, pixels_per_point: f32, light: bool) -> bool {
    use windows_sys::Win32::Graphics::Gdi::{SetDIBitsToDevice, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS};
    let Some(expected_len) = (width as usize).checked_mul(height as usize).and_then(|n| n.checked_mul(4)) else { return false };
    if width == 0 || height == 0 || width > i32::MAX as u32 || height > i32::MAX as u32 || expected_len > MAX_SURFACE_BYTES { return false; }
    request(width, height, pixels_per_point, light);
    let Some(mut rgba) = cached_frame(width, height, light) else { return false };
    if rgba.len() < expected_len { return false; }
    // Win32 32-bit BI_RGB DIBs are BGRA; rust-glass exposes RGBA.
    for px in rgba.chunks_exact_mut(4) { px.swap(0, 2); }
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width as i32,
            biHeight: -(height as i32),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            biSizeImage: expected_len as u32,
            ..unsafe { std::mem::zeroed() }
        },
        bmiColors: [unsafe { std::mem::zeroed() }],
    };
    unsafe { SetDIBitsToDevice(dc, 0, 0, width, height, 0, 0, 0, height, rgba.as_ptr().cast(), &info, DIB_RGB_COLORS); }
    true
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
