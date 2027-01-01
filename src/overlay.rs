//! Click-through windows to draw in, and a look at the screen behind them for the glass to bend.

use crate::{lens_cache, shape::Behind};
use std::ptr::{null, null_mut};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tiny_skia::{Color, PixmapMut};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::UI::Magnification::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::w;

pub fn to_bgra(data: &mut [u8]) {
    data.as_chunks_mut::<4>().0.iter_mut().for_each(|p| p.swap(0, 2));
}

pub unsafe fn dib(w: i32, h: i32) -> (HBITMAP, *mut u8) {
    unsafe {
        let mut info: BITMAPINFO = std::mem::zeroed();
        let size = size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader = BITMAPINFOHEADER { biSize: size, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() };
        let mut bits = null_mut();
        let bitmap = CreateDIBSection(null_mut(), &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        (bitmap, bits as *mut u8)
    }
}

/// A picture in memory that Windows can also draw into, resized in steps.
struct Canvas {
    dc: HDC,
    bitmap: HBITMAP,
    bits: *mut u8,
    w: i32,
    h: i32,
}

impl Canvas {
    unsafe fn new() -> Self {
        Canvas { dc: unsafe { CreateCompatibleDC(null_mut()) }, bitmap: null_mut(), bits: null_mut(), w: 0, h: 0 }
    }

    unsafe fn fit(&mut self, w: i32, h: i32) -> bool {
        if w <= 0 || h <= 0 || self.dc.is_null() {
            return false;
        }
        if w <= self.w && h <= self.h && i64::from(w) * i64::from(h) * 6 > i64::from(self.w) * i64::from(self.h) {
            return true;
        }
        let up = |n: i32| (n + 63) / 64 * 64;
        let (w, h) = (up(w), up(h));
        unsafe {
            let (bitmap, bits) = dib(w, h);
            if bitmap.is_null() {
                return false;
            }
            if bits.is_null() || SelectObject(self.dc, bitmap).is_null() {
                DeleteObject(bitmap);
                return false;
            }
            if !self.bitmap.is_null() {
                DeleteObject(self.bitmap);
            }
            (self.bitmap, self.bits, self.w, self.h) = (bitmap, bits, w, h);
        }
        true
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            // Delete the DC first so its selected bitmap is no longer selected.
            if !self.dc.is_null() {
                DeleteDC(self.dc);
            }
            if !self.bitmap.is_null() {
                DeleteObject(self.bitmap);
            }
        }
    }
}

/// A click-through window that Windows blends over everything else.
pub struct Overlay {
    pub hwnd: HWND,
    canvas: Canvas,
    pub visible: bool,
    /// 0 to 255.
    pub opacity: u8,
}

impl Overlay {
    pub unsafe fn new(class: *const u16, title: *const u16, instance: HINSTANCE) -> Self {
        let style = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        unsafe {
            let hwnd = CreateWindowExW(style, class, title, WS_POPUP, 0, 0, 1, 1, null_mut(), null_mut(), instance, null());
            Overlay { hwnd, canvas: Canvas::new(), visible: false, opacity: 255 }
        }
    }

    /// Lets `draw` fill a clear picture `w` by `h`, then shows it with its corner at `x`, `y`.
    pub unsafe fn paint(&mut self, x: i32, y: i32, w: i32, h: i32, draw: impl FnOnce(&mut PixmapMut)) {
        unsafe {
            if self.hwnd.is_null() || w < 1 || h < 1 || !self.canvas.fit(w, h) {
                self.hide();
                return;
            }
            GdiFlush();
            let wide = self.canvas.w;
            let data = std::slice::from_raw_parts_mut(self.canvas.bits, (wide * h * 4) as usize);
            let Some(mut pic) = PixmapMut::from_bytes(data, wide as u32, h as u32) else {
                self.hide();
                return;
            };
            pic.fill(Color::TRANSPARENT);
            draw(&mut pic);
            to_bgra(data);
            let (op, alpha) = (AC_SRC_OVER as u8, AC_SRC_ALPHA as u8);
            let blend = BLENDFUNCTION { BlendOp: op, BlendFlags: 0, SourceConstantAlpha: self.opacity, AlphaFormat: alpha };
            let (at, size, zero) = (POINT { x, y }, SIZE { cx: w, cy: h }, POINT { x: 0, y: 0 });
            if UpdateLayeredWindow(self.hwnd, null_mut(), &at, &size, self.canvas.dc, &zero, 0, &blend, ULW_ALPHA) == 0 {
                // A stale layer is not a drawable replacement for the native cursor.
                self.hide();
                return;
            }
            if !self.visible {
                ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                self.visible = IsWindowVisible(self.hwnd) != 0;
            }
        }
    }

    pub unsafe fn hide(&mut self) {
        if self.visible {
            unsafe { ShowWindow(self.hwnd, SW_HIDE) };
            self.visible = false;
        }
    }

    /// Other apps keep raising themselves, so this has to be repeated.
    pub unsafe fn stay_on_top(&self) {
        if self.visible {
            unsafe { SetWindowPos(self.hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
        }
    }

    /// Keeps this window out of everything that reads the screen: us, screenshots and recordings.
    pub unsafe fn leave_out_of_captures(&self, out: bool) -> bool {
        let requested = if out { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE };
        unsafe {
            let mut actual = WDA_NONE;
            SetWindowDisplayAffinity(self.hwnd, requested) != 0
                && GetWindowDisplayAffinity(self.hwnd, &mut actual) != 0
                && actual == requested
        }
    }
}

/// What the pixels actually came from, not what a later capture was asked to do.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub enum CaptureSource {
    #[default]
    Missing,
    /// Windows' magnifier excluded our overlays.
    Filtered,
    /// Plain screen capture requested for the Windows menus, while our overlays are hidden.
    Bare,
    /// Plain screen capture with no reliable proof that our overlays were excluded.
    Fallback,
    /// Plain screen capture made throughout a confirmed window-display-affinity exclusion.
    FallbackExcluded,
}

/// One coherent snapshot: the pixels, their provenance, and the redraw serial.
#[derive(Clone, Default)]
pub struct Capture {
    pub shot: Arc<Behind>,
    pub source: CaptureSource,
    pub serial: u32,
}

impl Capture {
    /// Returns true for any change, including provenance alone.
    fn update(&mut self, mut shot: Behind, mut source: CaptureSource) -> bool {
        if source == CaptureSource::Missing
            || shot.w <= 0
            || shot.h <= 0
            || (shot.w as usize).checked_mul(shot.h as usize) != Some(shot.px.len())
        {
            shot = Behind::default();
            source = CaptureSource::Missing;
        }
        let same = (shot.x, shot.y, shot.w, shot.h) == (self.shot.x, self.shot.y, self.shot.w, self.shot.h) && shot.px == self.shot.px;
        if same && source == self.source {
            return false;
        }
        if !same {
            self.shot = Arc::new(shot);
        }
        self.source = source;
        self.serial = self.serial.wrapping_add(1);
        true
    }

    fn clear(&mut self) {
        self.update(Behind::default(), CaptureSource::Missing);
    }
}

#[derive(Clone, Copy, Default)]
struct Want {
    on: bool,
    moving: bool,
    /// Copy the screen as it is, instead of looking through our windows.
    bare: bool,
    area: (i32, i32, i32, i32),
    /// Changes when switching capture modes or changing the overlays' exclusion policy.
    epoch: u64,
    excluding: bool,
}

struct Shared {
    want: Mutex<Want>,
    /// A Windows event, so that the thread can wait for this and for window messages at once.
    asked: usize,
    shot: Mutex<Capture>,
}

impl Shared {
    fn wake(&self) {
        if self.asked != 0 {
            unsafe { SetEvent(self.asked as HANDLE) };
        }
    }

    /// A slow read can finish after the main thread has changed modes or display affinity.
    /// Check the request under the same lock used for those transitions, then publish atomically.
    fn publish(&self, epoch: u64, shot: Behind, source: CaptureSource) -> Option<bool> {
        let want = self.want.lock().unwrap();
        if !want.on
            || want.epoch != epoch
            || source != CaptureSource::Missing && (source == CaptureSource::Bare) != want.bare
            || source == CaptureSource::FallbackExcluded && !want.excluding
        {
            return None;
        }
        Some(self.shot.lock().unwrap().update(shot, source))
    }
}

/// Reads the screen around the cursor. A read takes about 10 ms, so it runs beside the animation.
/// Nothing is stored or sent anywhere: each picture replaces the last one in memory.
pub struct Eye(Arc<Shared>);

impl Eye {
    /// `ours` are the windows to look through. The last one is told when something changes under a still cursor.
    pub fn new(ours: [HWND; 4]) -> Self {
        let asked = unsafe { CreateEventW(null(), 0, 0, null()) } as usize;
        let shared = Arc::new(Shared { want: Default::default(), asked, shot: Default::default() });
        // window handles may be used from any thread, but only numbers may travel there
        let (theirs, ours) = (shared.clone(), ours.map(|w| w as usize));
        let (ready, started) = std::sync::mpsc::channel();
        std::thread::spawn(move || unsafe {
            let ours = ours.map(|w| w as HWND);
            MagInitialize();
            let lens = Vec::from_iter(magnifier(ours, 256));
            _ = ready.send(());
            watch(&theirs, ours, lens)
        });
        // the magnifier only gives pictures to the first thread that starts it, so nobody may go before
        _ = started.recv();
        Eye(shared)
    }

    pub fn look(&self, x: i32, y: i32, w: i32, h: i32, moving: bool) {
        self.ask(false, (x, y, w, h), moving);
    }

    /// For when our windows are hidden: also sees Windows' own menus.
    pub fn look_bare(&self, area: (i32, i32, i32, i32), moving: bool) {
        self.ask(true, area, moving);
    }

    fn ask(&self, bare: bool, area: (i32, i32, i32, i32), moving: bool) {
        let mut want = self.0.want.lock().unwrap();
        let switched = !want.on || want.bare != bare;
        let wake = switched || moving && !want.moving;
        if switched {
            want.epoch = want.epoch.wrapping_add(1);
            self.0.shot.lock().unwrap().clear();
        }
        *want = Want { on: true, moving, bare, area, ..*want };
        drop(want);
        if wake {
            self.0.wake();
        }
    }

    /// Change window-display affinity while invalidating in-flight screen reads. A fallback
    /// started before or during this transition cannot be certified by its eventual success.
    /// Keep the last published frame (whose provenance already describes that earlier read).
    pub fn with_capture_affinity(&self, excluding: bool, change: impl FnOnce() -> bool) -> bool {
        self.set_excluding(false);
        let ok = change();
        self.set_excluding(excluding && ok);
        self.0.wake();
        ok
    }

    fn set_excluding(&self, excluding: bool) {
        let mut want = self.0.want.lock().unwrap();
        want.excluding = excluding;
        want.epoch = want.epoch.wrapping_add(1);
    }

    pub fn snapshot(&self) -> Capture {
        self.0.shot.lock().unwrap().clone()
    }

    pub fn close(&self) {
        let mut want = self.0.want.lock().unwrap();
        if want.on {
            want.on = false;
            want.epoch = want.epoch.wrapping_add(1);
            self.0.shot.lock().unwrap().clear();
            drop(want);
            self.0.wake();
        }
    }

    // The existing opt-in, real-screen test uses these convenience reads.
    #[cfg(test)]
    fn clean(&self) -> bool {
        self.snapshot().source == CaptureSource::Filtered
    }

    #[cfg(test)]
    fn latest(&self) -> Arc<Behind> {
        self.snapshot().shot
    }
}

/// The widest area the magnifier can read: Windows' magnifier copies past the end of its picture of the
/// screen, and crashes us, when its block is larger than the main screen (2048 on a 1920 by 1080 one did).
pub fn most() -> i32 {
    let m = |i| unsafe { GetSystemMetrics(i) };
    m(SM_CXSCREEN).min(m(SM_CYSCREEN)) / 256 * 256
}

/// Cuts a span from `lo` to `hi` that is longer than `most` down to `most`, around `mid` where it can.
pub fn fit((lo, hi): (i32, i32), mid: i32, most: i32) -> (i32, i32) {
    if hi - lo <= most {
        return (lo, hi);
    }
    let lo = (mid - most / 2).clamp(lo, hi - most);
    (lo, lo + most)
}

/// What the magnifier saw last. It hands over its pictures through a function without any context.
static SEEN: Mutex<Option<Behind>> = Mutex::new(None);
/// The active lens and piece to keep: x, y, width, height. Ignore callbacks from other lenses.
static PIECE: Mutex<Option<(usize, [usize; 4])>> = Mutex::new(None);

#[rustfmt::skip]
unsafe extern "system" fn seen(
    lens: HWND, from: *mut core::ffi::c_void, head: MAGIMAGEHEADER, _: *mut core::ffi::c_void, _: MAGIMAGEHEADER, _: RECT, _: RECT, _: HRGN,
) -> i32 {
    let (w, h, wide) = (head.width as usize, head.height as usize, head.stride as usize);
    let request = PIECE.lock().unwrap();
    let Some((active, piece @ [x, y, pw, ph])) = *request else { return 1 };
    if active != lens as usize {
        return 1;
    }
    let offset = head.offset as usize;
    if !from.is_null()
        && x.checked_add(pw).is_some_and(|right| right <= w)
        && y.checked_add(ph).is_some_and(|bottom| bottom <= h)
        && w.checked_mul(4).is_some_and(|row| row <= wide)
        && let Some(len) = wide.checked_mul(h)
        && offset.checked_add(len).is_some_and(|end| end <= head.cbSize && end <= isize::MAX as usize)
    {
        // SAFETY: the bounds were checked against the buffer size in the OS-provided header.
        let bytes = unsafe { std::slice::from_raw_parts((from as *const u8).add(offset), len) };
        if let Some(px) = copy_piece(bytes, wide, piece) {
            *SEEN.lock().unwrap() = Some(Behind { x: 0, y: 0, w: pw as i32, h: ph as i32, px });
        }
    }
    1
}

/// Crop top-down BGRA rows, including padded strides, directly into one RGB buffer.
/// An invalid or empty read is not a valid captured picture.
fn copy_piece(bytes: &[u8], stride: usize, [x, y, w, h]: [usize; 4]) -> Option<Vec<u32>> {
    if stride == 0 || w == 0 || h == 0 {
        return None;
    }
    let left = x.checked_mul(4)?;
    let right = x.checked_add(w)?.checked_mul(4)?;
    if right > stride || y.checked_add(h)?.checked_mul(stride)? > bytes.len() {
        return None;
    }
    let mut px = Vec::with_capacity(w.checked_mul(h)?);
    // Avoid a temporary allocation for every row.
    for row in bytes.chunks_exact(stride).skip(y).take(h) {
        px.extend(row[left..right].as_chunks::<4>().0.iter().map(|p| u32::from_le_bytes(*p) & 0xFFFFFF));
    }
    Some(px)
}

/// Windows' magnifier control, never shown. It is the only way to read the screen without our own
/// windows while screenshots and recordings still see them.
/// ponytail: its picture callback is marked as old by Microsoft. If it ever goes away we are back to
/// hiding from recordings while the glass bends; Windows.Graphics.Capture would be the next thing to try.
struct Lens {
    host: HWND,
    hwnd: HWND,
    side: i32,
}

impl Drop for Lens {
    fn drop(&mut self) {
        unsafe {
            // This runs on the capture worker which created the windows, between captures.
            // Destroying the host also destroys its child magnifier.
            DestroyWindow(self.host);
        }
    }
}

unsafe fn magnifier(mut ours: [HWND; 4], side: i32) -> Option<Lens> {
    unsafe {
        let style = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        let host = CreateWindowExW(style, w!("Static"), null(), WS_POPUP, 0, 0, side, side, null_mut(), null_mut(), null_mut(), null());
        if host.is_null() {
            return None;
        }
        if SetLayeredWindowAttributes(host, 0, 255, LWA_ALPHA) == 0 {
            DestroyWindow(host);
            return None;
        }
        let lens =
            CreateWindowExW(0, w!("Magnifier"), null(), WS_CHILD | WS_VISIBLE, 0, 0, side, side, host, null_mut(), null_mut(), null());
        let ready = !lens.is_null()
            && MagSetImageScalingCallback(lens, Some(seen)) != 0
            && MagSetWindowFilterList(lens, MW_FILTERMODE_EXCLUDE, ours.len() as i32, ours.as_mut_ptr()) != 0;
        if !ready {
            DestroyWindow(host); // takes the lens with it
        }
        ready.then(|| Lens { host, hwnd: lens, side })
    }
}

/// Pumps window messages for up to `pause` milliseconds, or until the event is set.
unsafe fn rest(asked: HANDLE, pause: u32) {
    unsafe {
        if asked.is_null() {
            // Event allocation can fail; don't busy-spin on an invalid handle or sleep forever.
            MsgWaitForMultipleObjects(0, null(), 0, pause.min(120), QS_ALLINPUT);
        } else {
            MsgWaitForMultipleObjects(1, &asked, 0, pause, QS_ALLINPUT);
        }
        let mut msg: MSG = std::mem::zeroed();
        while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
            DispatchMessageW(&msg);
        }
    }
}

unsafe fn watch(s: &Shared, ours: [HWND; 4], mut lenses: Vec<Lens>) {
    unsafe {
        let mut canvas = Canvas::new();
        let mut retry = Instant::now();
        let mut trusted = false;
        loop {
            let want = *s.want.lock().unwrap();
            if !want.on {
                rest(s.asked as HANDLE, INFINITE);
                continue;
            }
            let Some(area) = on_desktop(want.area) else {
                if s.publish(want.epoch, Behind::default(), CaptureSource::Missing) == Some(true) && !want.moving {
                    PostMessageW(ours[3], WM_NULL, 0, 0);
                }
                rest(s.asked as HANDLE, 120);
                continue;
            };
            // Do not change retry or driver trust in response to a discarded, old-epoch capture.
            let (mut next_retry, mut next_trusted) = (retry, trusted);
            let (shot, source) = if want.bare {
                (grab(&mut canvas, area), CaptureSource::Bare)
            } else {
                // An area too large for the magnifier is not a driver failure. Moving rapidly
                // back to a supported area should immediately be able to use the magnifier again.
                let eligible = lens_side(area.2, area.3).is_some_and(|side| side <= most());
                let attempt = eligible && Instant::now() >= retry;
                let clear = if attempt { look_through(&mut lenses, ours, area) } else { None };
                let clear = clear.filter(|shot| believable(shot, &mut next_trusted));
                if attempt && clear.is_none() {
                    next_retry = Instant::now() + Duration::from_secs(3);
                }
                match clear {
                    Some(shot) => (shot, CaptureSource::Filtered),
                    None => {
                        let source = if want.excluding { CaptureSource::FallbackExcluded } else { CaptureSource::Fallback };
                        (grab(&mut canvas, area), source)
                    }
                }
            };
            let Some(changed) = s.publish(want.epoch, shot, source) else { continue };
            (retry, trusted) = (next_retry, next_trusted);
            if changed && !want.moving {
                PostMessageW(ours[3], WM_NULL, 0, 0); // pixels or capture state changed under a still cursor
            }
            // at rest, look now and then, and more often while something moves behind the glass
            let pause = if want.moving {
                4
            } else if !changed {
                120
            } else {
                33
            };
            rest(s.asked as HANDLE, pause);
        }
    }
}

/// Stays on the desktop: outside it there is only black.
unsafe fn on_desktop((x, y, w, h): (i32, i32, i32, i32)) -> Option<(i32, i32, i32, i32)> {
    let m = |i| unsafe { GetSystemMetrics(i) };
    let (left, top) = (m(SM_XVIRTUALSCREEN), m(SM_YVIRTUALSCREEN));
    let (right, bottom) = (left + m(SM_CXVIRTUALSCREEN), top + m(SM_CYVIRTUALSCREEN));
    let (x1, y1) = ((x + w).min(right), (y + h).min(bottom));
    let (x, y) = (x.max(left), y.max(top));
    (x1 - x > 1 && y1 - y > 1).then_some((x, y, x1 - x, y1 - y))
}

/// Whether a picture shows all of an area that is on the desktop.
pub fn covers(shot: &Behind, area: (i32, i32, i32, i32)) -> bool {
    unsafe { on_desktop(area) }
        .is_some_and(|(x, y, w, h)| shot.x <= x && shot.y <= y && shot.x + shot.w >= x + w && shot.y + shot.h >= y + h)
}

/// Some graphics drivers only ever give the magnifier black pictures. So black means nothing until
/// it has shown something else once; after that it is a black screen.
fn believable(shot: &Behind, trusted: &mut bool) -> bool {
    *trusted = *trusted || shot.px.iter().any(|p| p & 0xF8F8F8 != 0);
    *trusted
}

fn lens_side(w: i32, h: i32) -> Option<i32> {
    if w <= 0 || h <= 0 {
        return None;
    }
    (w.max(h).checked_add(255)? / 256).checked_mul(256)
}

/// Always reads a block as large as the lens and cuts the wanted piece out of it: Windows crashes when
/// a magnifier is resized while it works, so keep a bounded cache of fixed-size controls.
unsafe fn look_through(lenses: &mut Vec<Lens>, mut ours: [HWND; 4], (x, y, w, h): (i32, i32, i32, i32)) -> Option<Behind> {
    let m = |i| unsafe { GetSystemMetrics(i) };
    let (left, top, wide, tall) = (m(SM_XVIRTUALSCREEN), m(SM_YVIRTUALSCREEN), m(SM_CXVIRTUALSCREEN), m(SM_CYVIRTUALSCREEN));
    unsafe {
        let side = lens_side(w, h)?;
        // the app asks for no more than this, so it is only a guard
        if side > most() {
            return None;
        }
        let lens = lens_cache::get_or_insert(lenses, side, |l| l.side, || magnifier(ours, side))?;
        // slide the block so that it stays on the desktop
        let (bx, by) = (x.min(left + wide - side).max(left), y.min(top + tall - side).max(top));
        // Hiding the normal cursor makes Windows forget this list, so say it every time.
        // A callback triggered by this filter update is not a frame from the new source.
        if MagSetWindowFilterList(lens.hwnd, MW_FILTERMODE_EXCLUDE, ours.len() as i32, ours.as_mut_ptr()) == 0 {
            return None;
        }
        *SEEN.lock().unwrap() = None;
        *PIECE.lock().unwrap() = Some((lens.hwnd as usize, [x - bx, y - by, w, h].map(|v| v as usize)));
        let ok = MagSetWindowSource(lens.hwnd, RECT { left: bx, top: by, right: bx + side, bottom: by + side }) != 0;
        *PIECE.lock().unwrap() = None;
        let shot = SEEN.lock().unwrap().take();
        if !ok {
            return None;
        }
        let shot = shot?;
        Some(Behind { x, y, ..shot })
    }
}

unsafe fn grab(canvas: &mut Canvas, (x, y, w, h): (i32, i32, i32, i32)) -> Behind {
    unsafe {
        if !canvas.fit(w, h) {
            return Behind::default();
        }
        let screen = GetDC(null_mut());
        if screen.is_null() {
            return Behind::default();
        }
        let ok = BitBlt(canvas.dc, 0, 0, w, h, screen, x, y, SRCCOPY) != 0;
        ReleaseDC(null_mut(), screen);
        GdiFlush();
        if !ok {
            return Behind::default();
        }
        let all = std::slice::from_raw_parts(canvas.bits as *const u32, (canvas.w * h) as usize);
        let px = all.chunks(canvas.w as usize).flat_map(|row| &row[..w as usize]).map(|p| p & 0xFFFFFF).collect();
        Behind { x, y, w, h, px }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::UI::HiDpi::*;

    /// Needs a real screen: `cargo test --release -- --ignored recordings`. Shows a red square for a moment.
    /// One test for everything, because Windows gives magnifier pictures to one thread per program.
    #[test]
    #[ignore]
    fn recordings_see_us_but_the_glass_does_not() {
        unsafe {
            // like the app, or Windows shows a scaled screen and the sizes below mean something else
            SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            let mut ours = [0; 4].map(|_| Overlay::new(w!("Static"), null(), null_mut()));
            let eye = Eye::new([ours[0].hwnd, ours[1].hwnd, ours[2].hwnd, ours[3].hwnd]);
            assert_ne!(MagInitialize(), 0); // like the app: after the eye, never before
            looking_around_wildly_is_safe(&eye);
            wider_than_the_screen_is_safe(&eye);
            assert_ne!(MagShowSystemCursor(0), 0);
            assert_ne!(MagShowSystemCursor(1), 0);
            let (x, y, n) = (300, 300, 200);
            ours[2].paint(x, y, n, n, |p| p.fill(Color::from_rgba8(255, 0, 0, 255)));
            std::thread::sleep(Duration::from_millis(200));
            let red = |b: &Behind| b.px.iter().filter(|p| **p == 0xFF0000).count();
            let start = Instant::now();
            while start.elapsed() < Duration::from_secs(2) {
                eye.look(x - 50, y - 50, n + 100, n + 100, true);
                std::thread::sleep(Duration::from_millis(5));
            }
            let glass = eye.latest();
            let recorder = grab(&mut Canvas::new(), (x, y, n, n));
            println!("glass sees {} red pixels of {}, a recorder {}", red(&glass), glass.px.len(), red(&recorder));
            assert!(eye.clean());
            assert_eq!((glass.w, glass.h), (n + 100, n + 100));
            assert!(red(&glass) < 400);
            // the piece cut out has to be the right one: compare what is above the square
            let above = grab(&mut Canvas::new(), (x - 50, y - 50, n + 100, 40));
            let same = glass.px.iter().zip(&above.px).filter(|(a, b)| a == b).count();
            println!("{same} of {} pixels above it match", above.px.len());
            assert!(same * 10 > above.px.len() * 9);
            assert_eq!(red(&recorder), (n * n) as usize);
        }
    }

    /// A fast mouse across two screens asks for an area wider than the main screen, which once crashed
    /// Windows' magnifier.
    fn wider_than_the_screen_is_safe(eye: &Eye) {
        let (left, wide) = unsafe { (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_CXVIRTUALSCREEN)) };
        let widths = (1000..wide).step_by(200);
        let too_wide = widths.clone().any(|w| (w + 255) / 256 * 256 > most());
        for w in widths {
            eye.look(left, 100, w, 200, true);
            // each one has to be read before the next, or the dangerous sizes could be skipped
            let start = Instant::now();
            while eye.latest().w != w && start.elapsed() < Duration::from_secs(2) {
                std::thread::sleep(Duration::from_millis(5));
            }
            assert_eq!(eye.latest().w, w);
        }
        if too_wide {
            assert!(!eye.clean(), "areas the magnifier cannot take are read the slower way");
        }
        // back to a normal area, which the magnifier takes again after its pause
        eye.look(left + 100, 100, 200, 200, true);
        let start = Instant::now();
        while !eye.clean() && start.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(eye.clean());
    }

    fn synthetic_eye() -> Eye {
        Eye(Arc::new(Shared { want: Default::default(), asked: 0, shot: Default::default() }))
    }

    fn sample() -> Behind {
        Behind { x: 5, y: 6, w: 1, h: 1, px: vec![0x123456] }
    }

    #[test]
    fn snapshot_updates_pixels_and_provenance_together() {
        let e = synthetic_eye();
        e.look(5, 6, 10, 10, false);
        let epoch = e.0.want.lock().unwrap().epoch;
        assert_eq!(e.0.publish(epoch, sample(), CaptureSource::Filtered), Some(true));
        let first = e.snapshot();
        assert_eq!(first.source, CaptureSource::Filtered);
        assert_eq!(first.shot.px, vec![0x123456]);
        // A different provenance with identical pixels still changes the redraw serial.
        assert_eq!(e.0.publish(epoch, sample(), CaptureSource::Fallback), Some(true));
        let second = e.snapshot();
        assert_eq!(second.source, CaptureSource::Fallback);
        assert_eq!(second.serial, first.serial.wrapping_add(1));
        assert!(Arc::ptr_eq(&first.shot, &second.shot));
        assert_eq!(first.source, CaptureSource::Filtered, "an older snapshot remains coherent");
        assert_eq!(e.0.publish(epoch, sample(), CaptureSource::Fallback), Some(false));
        assert_eq!(e.0.publish(epoch, Behind::default(), CaptureSource::Filtered), Some(true));
        let failed = e.snapshot();
        assert_eq!(failed.source, CaptureSource::Missing);
        assert!(failed.shot.px.is_empty());
    }

    #[test]
    fn switching_mode_or_closing_rejects_in_flight_frames() {
        let e = synthetic_eye();
        e.look(5, 6, 10, 10, false);
        let desktop = e.0.want.lock().unwrap().epoch;
        e.0.publish(desktop, sample(), CaptureSource::Filtered);
        e.look_bare((5, 6, 10, 10), false);
        let menu = e.0.want.lock().unwrap().epoch;
        assert_ne!(desktop, menu);
        assert_eq!(e.snapshot().source, CaptureSource::Missing);
        assert_eq!(e.0.publish(desktop, sample(), CaptureSource::Filtered), None);
        assert_eq!(e.0.publish(menu, sample(), CaptureSource::Filtered), None, "a bare request cannot publish a desktop frame");
        assert_eq!(e.0.publish(menu, sample(), CaptureSource::Bare), Some(true));
        assert_eq!(e.snapshot().source, CaptureSource::Bare);
        e.close();
        assert_eq!(e.snapshot().source, CaptureSource::Missing);
        assert_eq!(e.0.publish(menu, sample(), CaptureSource::Bare), None);
        e.look(15, 16, 10, 10, false);
        let new = e.0.want.lock().unwrap().epoch;
        e.look(20, 30, 20, 20, true);
        assert_eq!(e.0.want.lock().unwrap().epoch, new, "motion should not starve every in-flight read");
        assert_eq!(e.0.publish(menu, sample(), CaptureSource::Bare), None);
        assert_eq!(e.0.publish(new, sample(), CaptureSource::Fallback), Some(true));
    }

    #[test]
    fn affinity_changes_do_not_certify_old_or_in_flight_fallbacks() {
        let e = synthetic_eye();
        e.look(5, 6, 10, 10, false);
        let before = e.0.want.lock().unwrap().epoch;
        let mut during = before;
        assert!(e.with_capture_affinity(true, || {
            during = e.0.want.lock().unwrap().epoch;
            assert!(!e.0.want.lock().unwrap().excluding);
            assert_eq!(e.0.publish(before, sample(), CaptureSource::Fallback), None);
            assert_eq!(e.0.publish(during, sample(), CaptureSource::Fallback), Some(true));
            true
        }));
        let after = e.0.want.lock().unwrap().epoch;
        assert!(e.0.want.lock().unwrap().excluding);
        assert_eq!(e.snapshot().source, CaptureSource::Fallback, "success never relabels an old frame");
        assert_eq!(e.0.publish(during, sample(), CaptureSource::Fallback), None);
        assert_eq!(e.0.publish(after, sample(), CaptureSource::FallbackExcluded), Some(true));
        assert_eq!(e.snapshot().source, CaptureSource::FallbackExcluded);
        assert!(!e.with_capture_affinity(true, || false));
        let failed = e.0.want.lock().unwrap().epoch;
        assert!(!e.0.want.lock().unwrap().excluding);
        assert_eq!(e.0.publish(after, sample(), CaptureSource::FallbackExcluded), None);
        assert_eq!(e.0.publish(failed, sample(), CaptureSource::FallbackExcluded), None, "a failed WDA exclusion is not safe");
        assert_eq!(e.0.publish(failed, sample(), CaptureSource::Fallback), Some(true));
        assert_eq!(e.snapshot().source, CaptureSource::Fallback);
    }

    #[test]
    fn unsupported_lens_request_is_recognized_without_arithmetic_overflow() {
        assert_eq!(lens_side(100, 100), Some(256));
        assert_eq!(lens_side(256, 256), Some(256));
        assert_eq!(lens_side(256, 257), Some(512));
        assert_eq!(lens_side(256, 0), None);
        assert_eq!(lens_side(i32::MAX, 256), None);
    }

    #[test]
    fn capture_crop_preserves_pixel_order_and_stride() {
        // 3 pixels plus four padding bytes per row.
        let mut bytes = Vec::new();
        for row in 0..3u32 {
            for col in 0..3u32 {
                bytes.extend((0xFF000000 | (row << 16) | col).to_le_bytes());
            }
            bytes.extend([0xFF; 4]);
        }
        assert_eq!(copy_piece(&bytes, 16, [1, 1, 2, 2]), Some(vec![0x10001, 0x10002, 0x20001, 0x20002]));
        assert_eq!(copy_piece(&bytes, 16, [usize::MAX, 0, 2, 1]), None);
        assert_eq!(copy_piece(&bytes, 16, [3, 0, 2, 1]), None);
        assert_eq!(copy_piece(&bytes, 16, [0, 2, 2, 2]), None);
        assert_eq!(copy_piece(&bytes, 0, [0, 0, 1, 1]), None);
        assert_eq!(copy_piece(&bytes, 16, [0, 0, 0, 1]), None);
    }

    #[test]
    fn capture_callback_ignores_inactive_lenses() {
        // Synthetic one-pixel OS-style buffer; does not capture the desktop.
        let mut pixel = 0xFF123456u32.to_le_bytes();
        let callback = |lens: usize, pixel: &mut [u8; 4]| unsafe {
            let head = MAGIMAGEHEADER { width: 1, height: 1, stride: 4, offset: 0, cbSize: 4, ..std::mem::zeroed() };
            seen(
                lens as HWND,
                pixel.as_mut_ptr().cast(),
                head,
                null_mut(),
                std::mem::zeroed(),
                std::mem::zeroed(),
                std::mem::zeroed(),
                null_mut(),
            );
        };
        *SEEN.lock().unwrap() = None;
        *PIECE.lock().unwrap() = Some((77, [0, 0, 1, 1]));
        callback(88, &mut pixel);
        assert!(SEEN.lock().unwrap().is_none());
        callback(77, &mut pixel);
        assert_eq!(SEEN.lock().unwrap().take().unwrap().px, vec![0x123456]);
        *PIECE.lock().unwrap() = None;
        callback(77, &mut pixel);
        assert!(SEEN.lock().unwrap().is_none());
    }

    #[test]
    fn dropped_lens_releases_hidden_native_host_and_child() {
        unsafe {
            // Use only hidden test windows, not the real magnifier or the active mouse.
            let host = CreateWindowExW(0, w!("Static"), null(), WS_POPUP, 0, 0, 16, 16, null_mut(), null_mut(), null_mut(), null());
            assert!(!host.is_null());
            let hwnd = CreateWindowExW(0, w!("Static"), null(), WS_CHILD, 0, 0, 16, 16, host, null_mut(), null_mut(), null());
            assert!(!hwnd.is_null());
            let lens = Lens { host, hwnd, side: 16 };
            assert_ne!(IsWindow(host), 0);
            assert_ne!(IsWindow(hwnd), 0);
            drop(lens);
            assert_eq!(IsWindow(host), 0);
            assert_eq!(IsWindow(hwnd), 0);
        }
    }

    #[test]
    fn failed_layer_update_does_not_report_a_visible_cursor() {
        unsafe {
            // A regular (non-layered) hidden window rejects UpdateLayeredWindow.
            let hwnd = CreateWindowExW(0, w!("Static"), null(), WS_POPUP, 0, 0, 16, 16, null_mut(), null_mut(), null_mut(), null());
            assert!(!hwnd.is_null());
            let mut overlay = Overlay { hwnd, canvas: Canvas::new(), visible: false, opacity: 255 };
            overlay.paint(0, 0, 16, 16, |pic| pic.fill(Color::from_rgba8(255, 255, 255, 255)));
            assert!(!overlay.visible);
            assert_eq!(IsWindowVisible(hwnd), 0);
            DestroyWindow(hwnd);
        }
    }

    #[test]
    fn black_is_not_believed_until_something_else_was_seen() {
        let shot = |px: [u32; 2]| Behind { x: 0, y: 0, w: 2, h: 1, px: px.to_vec() };
        let mut trusted = false;
        assert!(!believable(&shot([0, 0x020202]), &mut trusted));
        assert!(believable(&shot([0, 0x000040]), &mut trusted));
        assert!(believable(&shot([0, 0]), &mut trusted), "now it is a black screen");
    }

    #[test]
    fn long_areas_are_cut_around_the_cursor() {
        assert_eq!(fit((0, 500), 100, 1000), (0, 500));
        assert_eq!(fit((0, 3000), 1500, 1000), (1000, 2000));
        assert_eq!(fit((0, 3000), 2900, 1000), (2000, 3000));
        assert_eq!(fit((0, 3000), 10, 1000), (0, 1000));
    }

    /// A fast mouse makes the area jump and change size all the time, which once crashed Windows' magnifier.
    fn looking_around_wildly_is_safe(eye: &Eye) {
        let (mut n, mut missed, start) = (7u32, 0, Instant::now());
        while start.elapsed() < Duration::from_secs(20) {
            n = n.wrapping_mul(1664525).wrapping_add(1013904223);
            let r = |shift: u32, most: i32| (n >> shift & 0xFFF) as i32 * most / 4096;
            eye.look(r(4, 2100) - 100, r(12, 1200) - 80, 60 + r(8, 900), 60 + r(16, 900), true);
            std::thread::sleep(Duration::from_millis(7));
            missed += (start.elapsed().as_secs() > 0 && !eye.clean()) as u32;
        }
        assert_eq!(missed, 0);
    }
}
