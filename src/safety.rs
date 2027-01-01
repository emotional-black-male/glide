//! Independent fail-open cursor lease. The helper only has current-user permissions;
//! it can restore the ordinary cursor, but cannot access the secure desktop.

use std::os::windows::process::CommandExt;
use std::process::{Child, Command};
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, SetLastError, WAIT_OBJECT_0, WAIT_TIMEOUT};
use windows_sys::Win32::System::Threading::{
    CREATE_NO_WINDOW, CreateEventW, EVENT_MODIFY_STATE, OpenEventW, OpenMutexW, OpenProcess, PROCESS_SYNCHRONIZE, ResetEvent, SetEvent,
    WaitForSingleObject,
};
use windows_sys::Win32::UI::Magnification::{MagInitialize, MagShowSystemCursor, MagUninitialize};
use windows_sys::Win32::UI::WindowsAndMessaging::{SPI_SETCURSORS, SystemParametersInfoW};
use windows_sys::core::w;

const READY_MS: u32 = 5000;
const POLL_MS: u32 = 100;
const RESTORE_RETRY: Duration = Duration::from_millis(500);
const LEASE_TIMEOUT: Duration = Duration::from_millis(2500);
// Win32's standard SYNCHRONIZE access right (also used by process handles).
const EVENT_WAIT: u32 = 0x0010_0000;

struct Handle(HANDLE);

impl Handle {
    fn new(raw: HANDLE) -> Option<Self> {
        (!raw.is_null()).then(|| Self(raw))
    }

    fn wait(&self, ms: u32) -> Option<bool> {
        match unsafe { WaitForSingleObject(self.0, ms) } {
            WAIT_OBJECT_0 => Some(true),
            WAIT_TIMEOUT => Some(false),
            _ => None,
        }
    }

    fn set(&self) -> bool {
        unsafe { SetEvent(self.0) != 0 }
    }

    fn reset(&self) -> bool {
        unsafe { ResetEvent(self.0) != 0 }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}

fn event_name(pid: u32, token: &str, kind: &str) -> Vec<u16> {
    format!("Local\\GlideGuard-{pid}-{token}-{kind}").encode_utf16().chain(std::iter::once(0)).collect()
}

fn create_event(pid: u32, token: &str, kind: &str, manual: bool) -> Option<Handle> {
    let name = event_name(pid, token, kind);
    // No inheritable handles or widened access; use the creating user's default
    // security descriptor. Never reuse a previously existing object.
    unsafe {
        SetLastError(0);
        let raw = CreateEventW(null(), manual.into(), 0, name.as_ptr());
        let already_exists = GetLastError() == ERROR_ALREADY_EXISTS;
        let handle = Handle::new(raw)?;
        (!already_exists).then_some(handle)
    }
}

fn open_event(pid: u32, token: &str, kind: &str, access: u32) -> Option<Handle> {
    let name = event_name(pid, token, kind);
    Handle::new(unsafe { OpenEventW(access, 0, name.as_ptr()) })
}

/// A ready helper is required before Glide can replace or hide the native cursor.
pub(crate) struct Guard {
    child: Child,
    armed: Handle,
    heartbeat: Handle,
    tripped: Handle,
    failed: bool,
}

impl Guard {
    pub(crate) fn start() -> Option<Self> {
        let pid = std::process::id();
        let token = format!("{:x}", SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_nanos());
        let ready = create_event(pid, &token, "ready", true)?;
        let cancelled = create_event(pid, &token, "cancelled", true)?;
        let armed = create_event(pid, &token, "armed", true)?;
        let heartbeat = create_event(pid, &token, "heartbeat", false)?;
        let tripped = create_event(pid, &token, "tripped", true)?;
        let child = Command::new(std::env::current_exe().ok()?)
            .args(["--guard", &pid.to_string(), &token])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .ok()?;
        let mut guard = Self { child, armed, heartbeat, tripped, failed: false };
        // A successful spawn alone says nothing about whether the child opened
        // our process or can use the native cursor API.
        if ready.wait(READY_MS) == Some(true) && guard.healthy() {
            Some(guard)
        } else {
            let _ = cancelled.set();
            None
        }
    }

    pub(crate) fn healthy(&mut self) -> bool {
        self.failed |= self.tripped.wait(0) != Some(false) || !matches!(self.child.try_wait(), Ok(None));
        !self.failed
    }

    pub(crate) fn pulse(&self) {
        if !self.heartbeat.set() {
            let _ = self.tripped.set();
        }
    }

    /// Arm immediately before the first native cursor modification. Do not
    /// disarm until the caller has actually restored the system cursor.
    pub(crate) fn arm(&self) -> bool {
        if self.failed || self.tripped.wait(0) != Some(false) {
            return false;
        }
        if !self.heartbeat.set() || !self.armed.set() {
            let _ = self.tripped.set();
            return false;
        }
        self.tripped.wait(0) == Some(false)
    }

    pub(crate) fn disarm(&self) {
        if !self.armed.reset() {
            let _ = self.tripped.set();
        }
    }
}

// The tripped state is permanent, so a stalled renderer cannot resume hiding
// the cursor by sending another heartbeat after it returns.
#[derive(Default)]
struct Lease {
    last: Option<Instant>,
    tripped: bool,
}

impl Lease {
    fn observe(&mut self, now: Instant, armed: bool, pulse: bool) -> bool {
        if !self.tripped {
            if !armed {
                self.last = None;
            } else if pulse || self.last.is_none() {
                self.last = Some(now);
            } else if self.last.is_some_and(|last| now.saturating_duration_since(last) >= LEASE_TIMEOUT) {
                self.tripped = true;
            }
        }
        self.tripped
    }
}

/// Helper entry point; no process termination or privilege elevation. Normal
/// user-desktop calls may fail during UAC or session transitions, so restoration
/// is repeated while a renderer with an expired lease is still running.
pub(crate) fn run_guard(pid: u32, token: &str) {
    if pid == 0 || pid == std::process::id() || token.is_empty() || token.len() > 32 || !token.bytes().all(|c| c.is_ascii_hexdigit()) {
        return;
    }
    let _ = run_guard_inner(pid, token);
}

fn run_guard_inner(pid: u32, token: &str) -> Option<()> {
    let parent = Handle::new(unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, pid) })?;
    // Keep the singleton object alive until the final cursor cleanup is done. A new
    // engine cannot hide the cursor while an older helper is still restoring it.
    let _singleton = Handle::new(unsafe { OpenMutexW(EVENT_WAIT, 0, w!("Local\\GlideCursor")) })?;
    // Never signal readiness before every event and the parent process are open.
    let ready = open_event(pid, token, "ready", EVENT_MODIFY_STATE)?;
    let cancelled = open_event(pid, token, "cancelled", EVENT_WAIT)?;
    let armed = open_event(pid, token, "armed", EVENT_WAIT)?;
    let heartbeat = open_event(pid, token, "heartbeat", EVENT_WAIT)?;
    let tripped = open_event(pid, token, "tripped", EVENT_WAIT | EVENT_MODIFY_STATE)?;
    if parent.wait(0) != Some(false) || cancelled.wait(0) != Some(false) || unsafe { MagInitialize() } == 0 {
        return None;
    }
    if cancelled.wait(0) != Some(false) || !ready.set() {
        unsafe { MagUninitialize() };
        return None;
    }

    let mut lease = Lease::default();
    let mut last_restore: Option<Instant> = None;
    loop {
        // If readiness timed out at this instant, the parent never modified the cursor.
        if cancelled.wait(0) == Some(true) {
            unsafe { MagUninitialize() };
            return None;
        }
        match parent.wait(POLL_MS) {
            Some(false) => {}
            // The original helper reset the configured cursor scheme after any
            // parent exit, including a crash while a visible stand-in was active.
            // Preserve that invariant even if the armed bit was later cleared.
            _ => break,
        }
        let now = Instant::now();
        let signaled = tripped.wait(0);
        match (armed.wait(0), heartbeat.wait(0), signaled) {
            (Some(armed), Some(pulse), Some(false)) => {
                lease.observe(now, armed, pulse);
            }
            _ => lease.tripped = true,
        }
        if lease.tripped {
            let _ = tripped.set();
            if last_restore.is_none_or(|last| now.saturating_duration_since(last) >= RESTORE_RETRY) {
                restore_cursor();
                last_restore = Some(now);
            }
        }
    }
    restore_cursor();
    unsafe { MagUninitialize() };
    Some(())
}

fn restore_cursor() {
    unsafe {
        MagShowSystemCursor(1);
        SystemParametersInfoW(SPI_SETCURSORS, 0, null_mut(), 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unarmed_lease_never_expires() {
        let mut lease = Lease::default();
        let t = Instant::now();
        assert!(!lease.observe(t, false, false));
        assert!(!lease.observe(t + Duration::from_secs(60), false, false));
    }

    #[test]
    fn armed_lease_is_kept_alive_by_heartbeats() {
        let mut lease = Lease::default();
        let t = Instant::now();
        assert!(!lease.observe(t, true, true));
        assert!(!lease.observe(t + Duration::from_secs(2), true, true));
        assert!(!lease.observe(t + Duration::from_secs(4), true, false));
        assert!(lease.observe(t + Duration::from_millis(4500), true, false));
    }

    #[test]
    fn arming_without_pulse_starts_a_grace_period() {
        let mut lease = Lease::default();
        let t = Instant::now();
        assert!(!lease.observe(t, true, false));
        assert!(!lease.observe(t + LEASE_TIMEOUT - Duration::from_millis(1), true, false));
        assert!(lease.observe(t + LEASE_TIMEOUT, true, false));
    }

    #[test]
    fn disarmed_lease_does_not_expire_and_rearm_has_fresh_grace() {
        let mut lease = Lease::default();
        let t = Instant::now();
        assert!(!lease.observe(t, true, true));
        assert!(!lease.observe(t + Duration::from_secs(1), false, false));
        assert!(!lease.observe(t + Duration::from_secs(60), true, false));
        assert!(lease.observe(t + Duration::from_secs(60) + LEASE_TIMEOUT, true, false));
    }

    #[test]
    fn a_trip_is_sticky_even_after_new_heartbeats_or_disarming() {
        let mut lease = Lease::default();
        let t = Instant::now();
        assert!(!lease.observe(t, true, true));
        assert!(lease.observe(t + LEASE_TIMEOUT, true, false));
        assert!(lease.observe(t + LEASE_TIMEOUT, true, true));
        assert!(lease.observe(t + LEASE_TIMEOUT, false, false));
    }
}
