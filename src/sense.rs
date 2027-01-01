//! What the badges report, and the click sounds.

use crate::fx::Part;
use crate::shape::{GRAB, OPEN, ZOOM_IN, ZOOM_OUT};
use crate::{mic, settings};
use std::ptr::null_mut;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use windows_sys::Win32::Globalization::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::Media::Audio::*;
use windows_sys::Win32::System::DataExchange::GetClipboardSequenceNumber;
use windows_sys::Win32::System::SystemInformation::GetTickCount;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// When the mouse last did something, in milliseconds since Windows started.
static MOUSE: AtomicU32 = AtomicU32::new(0);
/// The cursor moves but the mouse is silent: Windows tells us nothing over programs that run as administrator, such
/// as Task Manager. Then the mouse and the keys cannot be told apart. The next thing the mouse says clears it.
static DEAF: AtomicBool = AtomicBool::new(false);

/// The mouse itself reported something.
pub fn mouse_spoke() {
    MOUSE.store(unsafe { GetTickCount() }, Relaxed);
    DEAF.store(false, Relaxed);
}

/// The cursor is somewhere else than before, however it got there.
pub fn cursor_moved() {
    if Hands::now().keys() {
        DEAF.store(true, Relaxed);
    }
}

fn down(key: VIRTUAL_KEY) -> bool {
    unsafe { GetAsyncKeyState(key as i32) as u16 & 0x8000 != 0 }
}

/// When there was input of any kind, when the mouse moved, and the time now. Which key it was is never known here.
pub struct Hands {
    input: u32,
    mouse: u32,
    tick: u32,
    readable: bool,
    deaf: bool,
}

impl Hands {
    pub fn now() -> Self {
        let mut last = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
        unsafe {
            let readable = GetLastInputInfo(&mut last) != 0;
            Hands { input: last.dwTime, mouse: MOUSE.load(Relaxed), tick: GetTickCount(), readable, deaf: DEAF.load(Relaxed) }
        }
    }

    /// The last input did not come from the mouse. A mouse on the move is heard about a little late, hence the 50.
    // ponytail: two-finger scrolling on some touchpads may pass for typing; ask for a text caret if that bothers anyone
    fn keys(&self) -> bool {
        self.readable && !self.deaf && self.input.wrapping_sub(self.mouse) as i32 > 50
    }
}

/// Typing is a few keys in a row, not one shortcut.
#[derive(Default)]
struct Typing {
    seen: Option<u32>,
    strokes: u32,
    last: f64,
}

impl Typing {
    fn step(&mut self, hands: &Hands, shortcut: bool, now: f64) -> bool {
        if now - self.last > 1.2 {
            self.strokes = 0;
        }
        if !hands.readable {
            self.seen = None;
            self.strokes = 0;
            return false;
        }
        // The first observation is a baseline, not evidence of a new key press.
        let Some(seen) = self.seen.replace(hands.input) else {
            self.strokes = 0;
            return false;
        };
        // A mouse event can arrive after the input tick was first observed. Clear even
        // when the tick itself is unchanged. Shortcuts and deaf intervals also break a run.
        if shortcut || !hands.keys() {
            self.strokes = 0;
            return false;
        }
        if hands.input != seen {
            // LastInputInfo is not guaranteed to increase. Do not count an older,
            // stale or future input tick as a fresh stroke (wraparound is expected).
            if hands.input.wrapping_sub(seen) as i32 <= 0 || hands.tick.wrapping_sub(hands.input) >= 400 {
                self.strokes = 0;
            } else {
                (self.strokes, self.last) = ((self.strokes + 1).min(3), now);
            }
        }
        self.strokes >= 3
    }
}

/// Browsers and editors hide the mouse cursor while you type, which would take the badges away just then.
/// This remembers the cursor until the mouse moves. Games hide it while the mouse is in use, so they are left alone.
#[derive(Default)]
pub struct Kept {
    was: Option<usize>,
    shape: Option<usize>,
    mouse: u32,
    drop_at: Option<f64>,
}

impl Kept {
    pub fn step(&mut self, shape: Option<usize>, gone: bool, hands: &Hands, now: f64) -> Option<usize> {
        if !gone {
            *self = Kept { was: shape, ..Kept::default() };
            return shape;
        }
        // A hidden cursor can only be retained while we can distinguish keyboard
        // input from mouse activity. Give up on an unreadable snapshot or silent
        // movement instead of keeping a stale cursor until a raw mouse event arrives.
        if !hands.readable || hands.deaf {
            *self = Self::default();
            return None;
        }
        if let Some(was) = self.was.take()
            && hands.keys()
            && hands.tick.wrapping_sub(hands.input) < 400
        {
            (self.shape, self.mouse) = (Some(was), hands.mouse);
        }
        // normally the app shows its cursor again as soon as the mouse moves; if it does not, let go
        if hands.mouse != self.mouse && now > *self.drop_at.get_or_insert(now + 0.2) {
            self.shape = None;
        }
        self.shape
    }
}

/// Notices that a screenshot is about to be taken, so that the cursor can stay out of it.
#[derive(Default)]
pub struct Snip {
    until: f64,
    front: isize,
    tool: bool,
}

impl Snip {
    // ponytail: a tool that copies the screen the very moment PrtScn goes down can be quicker than us
    pub fn step(&mut self, now: f64) -> bool {
        let win = down(VK_LWIN) || down(VK_RWIN);
        // Win+Shift is held before the S, which is time enough. The lowest bit remembers a quick press.
        if unsafe { GetAsyncKeyState(VK_SNAPSHOT as i32) } != 0 || win && down(VK_SHIFT) {
            self.until = now + 2.0;
        } else if win {
            self.until = self.until.max(now + 0.3); // Win+PrtScn
        }
        let front = unsafe { GetForegroundWindow() };
        if front as isize != self.front {
            self.front = front as isize;
            let mut pid = 0;
            unsafe { GetWindowThreadProcessId(front, &mut pid) };
            self.tool = TOOLS.contains(&mic::program(pid).as_str());
        }
        self.tool || now < self.until
    }
}

const TOOLS: [&str; 6] = ["snippingtool.exe", "screenclippinghost.exe", "sharex.exe", "lightshot.exe", "greenshot.exe", "flameshot.exe"];

/// Things worth a badge, collected ten times a second.
#[derive(Default)]
pub struct News {
    clipboard: u32,
    language: String,
    copied_until: f64,
    language_until: f64,
    typing: Typing,
    pub done_until: f64,
}

impl News {
    pub fn new() -> Self {
        News::default()
    }

    pub fn parts(&mut self, now: f64) -> Vec<Part> {
        // Disabled badges do not query personal activity. The copy counter never contains clipboard text.
        if settings::is(settings::COPIED) {
            let clipboard = unsafe { GetClipboardSequenceNumber() };
            if self.clipboard != 0 && clipboard != self.clipboard {
                self.copied_until = now + 1.5;
            }
            self.clipboard = clipboard;
        } else {
            self.clipboard = 0;
            self.copied_until = 0.0;
        }
        if settings::is(settings::LANG) {
            let language = language();
            if language != self.language && !language.is_empty() {
                if !self.language.is_empty() {
                    self.language_until = now + 1.6;
                }
                self.language = language;
            }
        } else {
            self.language.clear();
            self.language_until = 0.0;
        }
        let typing = if settings::is(settings::TYPING) {
            let shortcut = [VK_CONTROL, VK_MENU, VK_LWIN, VK_RWIN].into_iter().any(down);
            self.typing.step(&Hands::now(), shortcut, now)
        } else {
            self.typing = Typing::default();
            false
        };
        let caps = settings::is(settings::CAPS) && unsafe { GetKeyState(VK_CAPITAL as i32) } & 1 != 0;
        // 0 off, 1 only when muted, 2 always while something uses it
        let mic = match mic::state() {
            mic::MUTED if settings::is(settings::MIC) => Some(true),
            mic::LIVE if settings::get(settings::MIC) == 2 => Some(false),
            _ => None,
        };
        let all = [
            (now < self.done_until, None, "Focus done"),
            (now < self.copied_until && settings::is(settings::COPIED), None, "Copied"),
            (mic.is_some(), mic, if mic == Some(true) { "Muted" } else { "Live" }),
            (typing && settings::is(settings::TYPING), None, "Typing"),
            (caps && settings::is(settings::CAPS), None, "Caps"),
            (now < self.language_until && settings::is(settings::LANG), None, &self.language),
        ];
        all.into_iter().filter(|p| p.0).map(|p| (p.1, p.2.to_string())).collect()
    }
}

/// The keyboard layout of the window in front. Null when Windows does not say, as for some consoles.
pub fn layout() -> HKL {
    unsafe { GetKeyboardLayout(GetWindowThreadProcessId(GetForegroundWindow(), null_mut())) }
}

/// Whether people need Ctrl+Alt with this key for typing. AltGr is Ctrl+Alt to Windows, so on an Italian keyboard
/// a shortcut on Ctrl+Alt+Plus would take away the "]". Rare signs do not count: on US International these keys
/// type ×, ¥ and µ, and the shortcuts are worth more.
pub fn types_a_letter(key: VIRTUAL_KEY, layout: HKL) -> bool {
    match typed(key, layout) {
        Ok(text) => text.chars().any(|c| c.is_ascii_graphic() || c.is_alphabetic() && c != 'µ'),
        Err(_) => true,
    }
}

struct Accent;

/// What Ctrl+Alt with this key types, or an accent that waits for its letter.
fn typed(key: VIRTUAL_KEY, layout: HKL) -> Result<String, Accent> {
    let mut held = [0u8; 256];
    for k in [VK_CONTROL, VK_LCONTROL, VK_MENU, VK_RMENU] {
        held[k as usize] = 0x80;
    }
    let mut text = [0u16; 8];
    let n = unsafe {
        let scan = MapVirtualKeyExW(key as u32, MAPVK_VK_TO_VSC, layout);
        // 4: leave alone what is being typed right now
        ToUnicodeEx(key as u32, scan, held.as_ptr(), text.as_mut_ptr(), text.len() as i32, 4, layout)
    };
    let n = usize::try_from(n).map_err(|_| Accent)?;
    Ok(String::from_utf16_lossy(&text[..n.min(text.len())]))
}

/// Keyboard language of the window being typed in, such as "EN".
fn language() -> String {
    unsafe {
        let layout = layout();
        let mut name = [0u16; 9];
        let n = GetLocaleInfoW(layout as usize as u32 & 0xFFFF, LOCALE_SISO639LANGNAME, name.as_mut_ptr(), 9);
        String::from_utf16_lossy(&name[..(n - 1).max(0) as usize]).to_uppercase()
    }
}

/// A short tick with the character of the material, as a WAV file in memory.
fn tick(material: usize) -> Vec<u8> {
    const RATE: u32 = 44100;
    let (pitch, len) = [(900.0, 0.06), (1700.0, 0.12), (520.0, 0.06), (260.0, 0.06f32), (900.0, 0.06)][material];
    let mut turn = 0.0f32;
    let samples: Vec<u8> = (0..(len * 1.2 * RATE as f32) as u32)
        .flat_map(|i| {
            let t = i as f32 / RATE as f32;
            turn += pitch * 0.55f32.powf((t / 0.05).min(1.0)) / RATE as f32;
            let wave = (turn * std::f32::consts::TAU).sin();
            let start = (t / 0.001).min(1.0); // no pop at the beginning
            ((wave * start * (-t * 7.0 / len).exp() * 0.12 * 32767.0) as i16).to_le_bytes()
        })
        .collect();
    let mut wav = Vec::with_capacity(44 + samples.len());
    wav.extend(b"RIFF");
    wav.extend((36 + samples.len() as u32).to_le_bytes());
    wav.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
    wav.extend(RATE.to_le_bytes());
    wav.extend((RATE * 2).to_le_bytes());
    wav.extend(b"\x02\0\x10\0data");
    wav.extend((samples.len() as u32).to_le_bytes());
    wav.extend(samples);
    wav
}

pub fn click(material: usize) {
    static SOUNDS: OnceLock<[Vec<u8>; 5]> = OnceLock::new();
    let wav = &SOUNDS.get_or_init(|| [0, 1, 2, 3, 4].map(tick))[material];
    unsafe { PlaySoundW(wav.as_ptr() as _, null_mut(), SND_MEMORY | SND_ASYNC | SND_NODEFAULT) };
}

/// Cursors that Chrome, Edge and apps made with them bring along. Windows has no such cursors and each
/// browser numbers them differently, so they are known by their look: # dark, o light, . empty, + in between.
const FOREIGN: [(usize, &[&[u8]]); 4] = [(ZOOM_IN, &MAGNIFIER_IN), (ZOOM_OUT, &MAGNIFIER_OUT), (OPEN, &OPEN_HAND), (GRAB, &GRABBING_HAND)];
const MAGNIFIER_IN: [&[u8]; 16] = [
    b"....####........",
    b"..##oooo##......",
    b".#oooooooo#.....",
    b".#ooo##ooo#.....",
    b"#oooo##oooo#....",
    b"#oo######oo#....",
    b"#oo######oo#....",
    b"#oooo##oooo#....",
    b".#ooo##ooo#.....",
    b".#oooooooo#.....",
    b"..##oooo####....",
    b"....####..###...",
    b"...........###..",
    b"............###.",
    b".............###",
    b"..............#.",
];
const MAGNIFIER_OUT: [&[u8]; 16] = [
    b"....####........",
    b"..##oooo##......",
    b".#oooooooo#.....",
    b".#oooooooo#.....",
    b"#oooooooooo#....",
    b"#oo######oo#....",
    b"#oo######oo#....",
    b"#oooooooooo#....",
    b".#oooooooo#.....",
    b".#oooooooo#.....",
    b"..##oooo####....",
    b"....####..###...",
    b"...........###..",
    b"............###.",
    b".............###",
    b"..............#.",
];
const OPEN_HAND: [&[u8]; 21] = [
    b".....................",
    b".....................",
    b".....................",
    b"............##.......",
    b"........##.#oo###....",
    b".......#oo##oo#+o#...",
    b".......#oo++oo#oo#...",
    b".......#+o++oo#oo###.",
    b"........#oo+oo#oo#+o#",
    b"........#oo+oo+oo#oo#",
    b"........#oo+oo+oo#o+#",
    b"....###.#oooooooo+o.#",
    b"...#oo.#+oooooooooo#.",
    b"...#oooo.oooooooooo#.",
    b"....#oooo#oooooooo+#.",
    b".....#oooooooooooo#..",
    b"......#ooooooooooo#..",
    b".......#ooooooooo#...",
    b"........#oooooooo#...",
    b"........#ooooooo#....",
    b".........#######.....",
];
const GRABBING_HAND: [&[u8]; 21] = [
    b"....................",
    b"....................",
    b"....................",
    b"....................",
    b"....................",
    b"....................",
    b"....................",
    b"............##......",
    b".........##+oo###...",
    b"........#oo+oo+oo#..",
    b"........#oo+oo+oo##.",
    b"........#oooooooo+o#",
    b".......#+oooooooooo#",
    b"......#o.oooooooooo#",
    b"......#oo#oooooooo+#",
    b"......#ooooooooooo#.",
    b"......#ooooooooooo#.",
    b".......#ooooooooo#..",
    b"........#oooooooo#..",
    b"........#ooooooo#...",
    b".........#######....",
];

/// How many of 32 by 32 pixels, drawn over mid grey, differ from one of the pictures above.
fn differs(px: &[u32; 1024], picture: &[&[u8]]) -> usize {
    let wrong = |(i, p): (usize, &u32)| {
        let want = picture.get(i / 32).and_then(|row| row.get(i % 32)).unwrap_or(&b'.');
        let is = match p >> 8 & 255 {
            0..64 => b'#',
            193.. => b'o',
            _ => b'.',
        };
        is != *want && *want != b'+'
    };
    px.iter().enumerate().filter(|&p| wrong(p)).count()
}

/// Which of our shapes a browser's cursor stands for.
fn foreign(px: &[u32; 1024]) -> Option<usize> {
    // These templates are neutral, drawn over mid grey. A coloured custom cursor
    // may otherwise match in the green channel alone, so leave it to the app.
    if px.iter().any(|p| {
        let (r, g, b) = (p >> 16 & 255, p >> 8 & 255, p & 255);
        r.max(g).max(b) - r.min(g).min(b) > 32
    }) {
        return None;
    }
    let mut matches = FOREIGN.map(|(shape, picture)| (differs(px, picture), shape));
    matches.sort_unstable();
    let best = matches[0];
    // ponytail: strict, so that nothing else is taken for one of these. At 300% scaling Windows blurs them too
    // much and the normal cursor stays; compare at the full size if someone misses them there.
    // Two equally plausible shapes are not enough evidence to replace the cursor.
    (best.0 < matches[1].0 && best.0 <= if best.1 >= OPEN { 44 } else { 24 }).then_some(best.1)
}

/// Looks at a cursor that is not one of Windows' own.
pub fn stranger(cursor: HCURSOR) -> Option<usize> {
    if cursor.is_null() {
        return None;
    }
    unsafe {
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader = BITMAPINFOHEADER { biSize: 40, biWidth: 32, biHeight: -32, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() };
        let mut bits = null_mut();
        let bitmap = CreateDIBSection(null_mut(), &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if bitmap.is_null() {
            return None;
        }
        if bits.is_null() {
            DeleteObject(bitmap);
            return None;
        }
        let dc = CreateCompatibleDC(null_mut());
        if dc.is_null() {
            DeleteObject(bitmap);
            return None;
        }
        let old = SelectObject(dc, bitmap);
        if old.is_null() {
            DeleteDC(dc);
            DeleteObject(bitmap);
            return None;
        }
        let px = &mut *(bits as *mut [u32; 1024]);
        px.fill(0x808080);
        let drawn = DrawIconEx(dc, 0, 0, cursor, 32, 32, 0, null_mut(), DI_NORMAL) != 0;
        let flushed = GdiFlush() != 0;
        let found = if drawn && flushed { foreign(px) } else { None };
        SelectObject(dc, old);
        DeleteObject(bitmap);
        DeleteDC(dc);
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn null_foreign_cursor_has_no_shape() {
        assert_eq!(stranger(null_mut()), None);
    }

    fn reference_pixels(picture: &[&[u8]]) -> [u32; 1024] {
        let mut px = [0x808080; 1024];
        for (y, row) in picture.iter().enumerate() {
            for (x, pixel) in row.iter().enumerate() {
                px[y * 32 + x] = match pixel {
                    b'#' => 0,
                    b'o' => 0xFFFFFF,
                    _ => 0x808080,
                };
            }
        }
        px
    }

    #[test]
    fn only_a_unique_neutral_foreign_shape_is_recognised() {
        for (shape, picture) in FOREIGN {
            assert_eq!(foreign(&reference_pixels(picture)), Some(shape));
        }
        let mut ambiguous = reference_pixels(&MAGNIFIER_IN);
        for (y, (inside, outside)) in MAGNIFIER_IN.iter().zip(MAGNIFIER_OUT).enumerate() {
            for (x, (a, b)) in inside.iter().zip(outside).enumerate() {
                if a != b {
                    ambiguous[y * 32 + x] = 0x808080;
                }
            }
        }
        assert_eq!(differs(&ambiguous, &MAGNIFIER_IN), differs(&ambiguous, &MAGNIFIER_OUT));
        assert!(differs(&ambiguous, &MAGNIFIER_IN) <= 24);
        assert_eq!(foreign(&ambiguous), None);

        let mut coloured = reference_pixels(&MAGNIFIER_IN);
        for pixel in &mut coloured {
            if *pixel == 0 {
                *pixel = 0xB00000; // still black in the green channel
            }
        }
        assert_eq!(differs(&coloured, &MAGNIFIER_IN), 0);
        assert_eq!(foreign(&coloured), None);
        assert_eq!(foreign(&[0x808080; 1024]), None);
    }

    /// Checks against a real browser, at the sizes Windows scales cursors to. Run by hand:
    /// GLIDE_BROWSER="path to chrome.dll" cargo test foreign -- --ignored --nocapture
    #[test]
    #[ignore = "needs a browser"]
    fn foreign_cursors_are_told_apart() {
        use windows_sys::Win32::System::LibraryLoader::*;
        let path: Vec<u16> = std::env::var("GLIDE_BROWSER").unwrap().encode_utf16().chain([0]).collect();
        unsafe {
            let dll = LoadLibraryExW(path.as_ptr(), null_mut(), LOAD_LIBRARY_AS_DATAFILE | LOAD_LIBRARY_AS_IMAGE_RESOURCE);
            assert!(!dll.is_null());
            for size in [32, 40, 48, 64] {
                let all = (1..=u16::MAX as usize).map(|id| LoadImageW(dll, id as _, IMAGE_CURSOR, size, size, 0)).filter(|c| !c.is_null());
                let found: Vec<_> = all.map(stranger).collect();
                let count = FOREIGN.map(|f| found.iter().filter(|s| **s == Some(f.0)).count());
                println!("{size}: {} cursors, {count:?}", found.len());
                assert_eq!(count, [1; 4], "at {size}");
            }
        }
    }

    /// Loads other keyboards for a moment: `cargo test -- --ignored letters --nocapture`
    #[test]
    #[ignore = "loads keyboards that may not be installed"]
    fn shortcuts_never_take_letters_away() {
        let keys = [('G', 'G' as u16), ('+', VK_OEM_PLUS), ('-', VK_OEM_MINUS), ('F', 'F' as u16), ('M', 'M' as u16)];
        let mut before = [null_mut(); 64];
        let n = unsafe { GetKeyboardLayoutList(64, before.as_mut_ptr()) } as usize;
        let taken = |id: &str| {
            let name: Vec<u16> = id.encode_utf16().chain([0]).collect();
            let layout = unsafe { LoadKeyboardLayoutW(name.as_ptr(), KLF_NOTELLSHELL) };
            let found: String = keys.iter().filter(|k| types_a_letter(k.1, layout)).map(|k| k.0).collect();
            let all = keys.map(|k| (k.0, typed(k.1, layout).unwrap_or("accent".into())));
            let all: Vec<_> = all.iter().filter(|k| !k.1.is_empty()).collect();
            if !before[..n].contains(&layout) {
                unsafe { UnloadKeyboardLayout(layout) };
            }
            println!("{id}: given up {found:?} of {all:?}");
            found
        };
        assert_eq!(taken("00000409"), ""); // US
        assert_eq!(taken("00020409"), ""); // US International, only rare signs
        assert!(taken("00000410").contains('+')); // Italian: ]
        assert!(taken("0000040a").contains('+')); // Spanish: ]
        assert_eq!(taken("00000407"), "+"); // German: ~, while the µ on M is rare
        for id in ["00000405", "0000040c", "00000415", "0000040e", "00000416", "00000816", "0000041f", "00000809", "00000445", "00000439"] {
            taken(id);
        }
    }

    #[test]
    fn typing_is_told_from_shortcuts_and_the_mouse() {
        let hands = |input, mouse| Hands { input, mouse, tick: input + 5, readable: true, deaf: false };
        let run = |shortcut, mouse: fn(u32) -> u32| {
            let mut t = Typing::default();
            t.step(&hands(9000, mouse(9000)), shortcut, 0.0);
            (1..=6).map(|i| t.step(&hands(9000 + i * 150, mouse(9000 + i * 150)), shortcut, i as f64 * 0.15)).collect::<Vec<_>>()
        };
        assert_eq!(run(false, |_| 5000), [false, false, true, true, true, true]);
        assert!(!run(true, |_| 5000).contains(&true)); // Ctrl held down
        assert!(!run(false, |i| i - 8).contains(&true)); // the mouse
        let mut t = Typing { seen: Some(9000), strokes: 3, last: 1.0 };
        assert!(t.step(&hands(9000, 5000), false, 2.0));
        assert!(!t.step(&hands(9000, 5000), false, 2.3)); // stopped
        // over Task Manager the mouse is silent, and moving it is not typing
        let mut t = Typing::default();
        assert!(!(1..=6).any(|i| t.step(&Hands { deaf: true, ..hands(9000 + i * 150, 5000) }, false, i as f64 * 0.15)));
    }

    #[test]
    fn typing_requires_a_fresh_uninterrupted_run() {
        let h = |input, mouse| Hands { input, mouse, tick: input + 5, readable: true, deaf: false };
        let mut t = Typing::default();
        // Startup input is not a stroke.
        assert!(!t.step(&h(9000, 8000), false, 0.0));
        assert!(!t.step(&h(9100, 8000), false, 0.1));
        assert!(!t.step(&h(9200, 8000), false, 0.2));
        assert!(t.step(&h(9300, 8000), false, 0.3));
        // Even delayed mouse evidence for the same input tick clears the badge.
        assert!(!t.step(&h(9300, 9300), false, 0.4));
        assert!(!t.step(&h(9400, 9300), false, 0.5));
        assert!(!t.step(&h(9500, 9300), false, 0.6));
        // A mouse click interrupts the sequence; two plus one is not three in a row.
        assert!(!t.step(&h(9600, 9600), false, 0.7));
        assert!(!t.step(&h(9700, 9600), false, 0.8));
        assert!(!t.step(&h(9800, 9600), false, 0.9));
        assert!(t.step(&h(9900, 9600), false, 1.0));
        assert!(!t.step(&h(9900, 9600), true, 1.1)); // shortcut
        assert!(!t.step(&h(10000, 9600), false, 1.2));
        assert!(!t.step(&h(10100, 9600), false, 1.3));
        assert!(t.step(&h(10200, 9600), false, 1.4));
        assert!(!t.step(&Hands { deaf: true, ..h(10200, 9600) }, false, 1.5));
    }

    #[test]
    fn typing_rejects_failed_or_out_of_order_input_samples() {
        let h = |input: u32, tick| Hands { input, mouse: input.wrapping_sub(1000), tick, readable: true, deaf: false };
        let mut t = Typing::default();
        assert!(!t.step(&h(9000, 9010), false, 0.0));
        assert!(!t.step(&h(9100, 9110), false, 0.1));
        assert!(!t.step(&h(9200, 9210), false, 0.2));
        assert!(!t.step(&h(9150, 9220), false, 0.3)); // older input
        assert!(!t.step(&h(9300, 9310), false, 0.4));
        assert!(!t.step(&h(9400, 9900), false, 0.5)); // stale input
        assert!(!t.step(&h(9500, 9450), false, 0.6)); // future input
        assert!(!t.step(&Hands { readable: false, ..h(0, 9600) }, false, 0.7));
        assert!(!t.step(&h(9600, 9610), false, 0.8)); // baseline after failure
        assert!(!t.step(&h(9700, 9710), false, 0.9));
        assert!(!t.step(&h(9800, 9810), false, 1.0));
        assert!(t.step(&h(9900, 9910), false, 1.1));
        assert!(!t.step(&Hands { readable: false, ..h(0, 10000) }, false, 1.2));
        assert!(!t.step(&h(10000, 10010), false, 1.3));
    }

    #[test]
    fn typing_accepts_tick_wraparound() {
        let h = |input: u32| Hands { input, mouse: u32::MAX - 1000, tick: input.wrapping_add(5), readable: true, deaf: false };
        let mut t = Typing::default();
        assert!(!t.step(&h(u32::MAX - 100), false, 0.0));
        assert!(!t.step(&h(u32::MAX - 20), false, 0.1));
        assert!(!t.step(&h(50), false, 0.2));
        assert!(t.step(&h(150), false, 0.3));
    }

    #[test]
    fn badges_stay_when_typing_hides_the_cursor_but_not_in_games() {
        let mut k = Kept::default();
        let h = |input, mouse| Hands { input, mouse, tick: input + 20, readable: true, deaf: false };
        assert_eq!(k.step(Some(2), false, &h(9000, 8000), 1.0), Some(2));
        assert_eq!(k.step(None, true, &h(9000, 8000), 1.1), Some(2)); // hidden by a key
        assert_eq!(k.step(None, true, &h(9500, 8000), 9.0), Some(2));
        assert_eq!(k.step(None, true, &h(9900, 9900), 9.1), Some(2)); // the mouse moves: a moment for the app
        assert_eq!(k.step(None, true, &h(9950, 9950), 9.4), None); // and it stays hidden
        assert_eq!(k.step(Some(1), false, &h(9990, 9990), 9.5), Some(1));
        assert_eq!(k.step(None, true, &h(9999, 9995), 9.6), None); // hidden while the mouse is in use
    }

    #[test]
    fn hidden_cursor_is_forgotten_when_input_is_unreliable() {
        let h = |input, mouse| Hands { input, mouse, tick: input + 20, readable: true, deaf: false };
        for failed in [Hands { readable: false, ..h(9200, 8000) }, Hands { deaf: true, ..h(9200, 8000) }] {
            let mut k = Kept::default();
            assert_eq!(k.step(Some(2), false, &h(9000, 8000), 1.0), Some(2));
            assert_eq!(k.step(None, true, &h(9100, 8000), 1.1), Some(2));
            // The raw mouse timestamp has not changed, but its movement or input
            // source is no longer reliable. Do not display or resurrect an old shape.
            assert_eq!(k.step(None, true, &failed, 1.2), None);
            assert_eq!(k.step(None, true, &h(9300, 8000), 1.3), None);

            assert_eq!(k.step(Some(1), false, &h(9400, 8000), 1.4), Some(1));
            assert_eq!(k.step(None, true, &h(9500, 8000), 1.5), Some(1));
        }
    }

    #[test]
    fn the_sounds_are_valid_and_quiet() {
        for m in 0..5 {
            let wav = tick(m);
            assert_eq!(wav.len(), 44 + u32::from_le_bytes(wav[40..44].try_into().unwrap()) as usize);
            let loudest = wav[44..].as_chunks::<2>().0.iter().map(|s| i16::from_le_bytes(*s).unsigned_abs()).max().unwrap();
            assert!((500..5000).contains(&loudest), "{loudest}");
        }
    }
}
