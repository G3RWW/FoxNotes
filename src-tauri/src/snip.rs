//! Taking a screenshot with Windows' own snipping overlay: FoxNotes steps aside, opens it, and
//! waits for a new picture on the clipboard. Nothing here runs outside a snip.

use std::ffi::c_void;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize,
};
use windows_sys::Win32::System::DataExchange::GetClipboardSequenceNumber;
use windows_sys::Win32::System::Threading::{
    OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowThreadProcessId, SW_SHOWNORMAL,
};
use windows_sys::core::{PCWSTR, w};

const SNIPPING_TOOL: PCWSTR = w!("ms-screenclip:");
const TICK: Duration = Duration::from_millis(200);
/// The overlay copies the screen when it opens, so the minimise animation must be over by then.
const MINIMISE: Duration = Duration::from_millis(300);
/// How long a picture may still arrive after the overlay has gone or the user has come back.
const GRACE: Duration = Duration::from_millis(1500);
const LIMIT: Duration = Duration::from_secs(60);

/// Whose window is in front.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Front {
    Snipper,
    FoxNotes,
    Other,
}

#[derive(Debug, PartialEq)]
enum Ending {
    Picture,
    /// The overlay closed without a picture.
    Cancelled,
    /// The user went back to FoxNotes.
    CameBack,
    TimedOut,
}

/// Decides when a snip is over, from what each look at the screen and clipboard finds.
#[derive(Default)]
struct Watch {
    seen_snipper: bool,
    /// FoxNotes has been out of the foreground since the snip began.
    left: bool,
    /// Since when it has looked over.
    over_since: Option<Duration>,
}

impl Watch {
    /// `now` is the time since the snip began; `picture` whether a new one is on the clipboard.
    fn step(&mut self, now: Duration, picture: bool, front: Front) -> Option<Ending> {
        if picture {
            return Some(Ending::Picture);
        }
        self.seen_snipper |= front == Front::Snipper;
        self.left |= front != Front::FoxNotes;
        let came_back = self.left && front == Front::FoxNotes;
        if came_back || (self.seen_snipper && front != Front::Snipper) {
            let since = *self.over_since.get_or_insert(now);
            if now.saturating_sub(since) >= GRACE {
                return Some(if came_back {
                    Ending::CameBack
                } else {
                    Ending::Cancelled
                });
            }
        } else {
            self.over_since = None;
        }
        (now >= LIMIT).then_some(Ending::TimedOut)
    }
}

fn is_snipper(exe_path: &str) -> bool {
    let name = exe_path.rsplit('\\').next().unwrap_or_default();
    ["SnippingTool.exe", "ScreenClippingHost.exe"]
        .iter()
        .any(|n| name.eq_ignore_ascii_case(n))
}

/// Brings the window back however the snip ends, errors included.
struct BringBack<'a>(&'a tauri::WebviewWindow);

impl Drop for BringBack<'_> {
    fn drop(&mut self) {
        let _ = self.0.unminimize();
        let _ = self.0.show();
        let _ = self.0.set_focus();
    }
}

/// Let the user take a snip and return it, or `None` when they didn't. `read` gets the
/// clipboard's picture, `None` when it holds something else. Blocks for up to a minute, so never
/// call it on the main thread.
pub fn take<T>(
    window: &tauri::WebviewWindow,
    read: impl Fn() -> Result<Option<T>, String>,
) -> Result<Option<T>, String> {
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    let Ok(_only) = ONE_AT_A_TIME.try_lock() else {
        return Err("another screenshot is still being taken".into());
    };
    let _back = BringBack(window);
    window.minimize().map_err(|e| e.to_string())?;
    std::thread::sleep(MINIMISE);
    let mut seen = clipboard_number();
    open_snipping_tool()?;

    let begun = Instant::now();
    let mut watch = Watch::default();
    let mut read_error = None;
    loop {
        std::thread::sleep(TICK);
        let mut picture = None;
        let number = clipboard_number();
        if number != seen {
            match read() {
                Ok(found) => {
                    picture = found;
                    seen = number;
                    read_error = None;
                }
                // Most likely another program is using the clipboard: `seen` stays, so the next
                // look tries again.
                Err(e) => read_error = Some(e),
            }
        }
        if watch
            .step(begun.elapsed(), picture.is_some(), front())
            .is_some()
        {
            return match (picture, read_error) {
                (None, Some(e)) => Err(e),
                (picture, _) => Ok(picture),
            };
        }
    }
}

/// Goes up each time the clipboard changes.
fn clipboard_number() -> u32 {
    // SAFETY: takes no arguments and only reads a counter.
    unsafe { GetClipboardSequenceNumber() }
}

fn open_snipping_tool() -> Result<(), String> {
    // SAFETY: no pointers but the reserved null one. Undone below when it succeeded.
    let com = unsafe {
        CoInitializeEx(
            std::ptr::null(),
            (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32,
        )
    };
    // SAFETY: the address is a constant, null-terminated string; every null here means "default".
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            std::ptr::null(),
            SNIPPING_TOOL,
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    if com >= 0 {
        // SAFETY: pairs with the successful CoInitializeEx above, on the same thread.
        unsafe { CoUninitialize() };
    }
    // Not a real handle: Windows documents values up to 32 as errors.
    if result as isize > 32 {
        Ok(())
    } else {
        Err("Windows couldn't open its snipping tool".into())
    }
}

fn front() -> Front {
    let mut process = 0;
    // SAFETY: a null window (nothing in front) is allowed and leaves `process` at 0, and
    // `process` outlives the call.
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), &mut process) };
    if process == std::process::id() {
        Front::FoxNotes
    } else if exe_path(process).is_some_and(|path| is_snipper(&path)) {
        Front::Snipper
    } else {
        Front::Other
    }
}

/// An open process handle, closed when dropped.
struct Process(HANDLE);

impl Drop for Process {
    fn drop(&mut self) {
        // SAFETY: the handle came from OpenProcess and is closed only here.
        unsafe { CloseHandle(self.0) };
    }
}

fn exe_path(process: u32) -> Option<String> {
    // SAFETY: takes plain values; the result is checked for null before use.
    let handle: *mut c_void = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, process) };
    if handle.is_null() {
        return None;
    }
    let handle = Process(handle);
    let mut path = [0u16; 1024];
    let mut length = path.len() as u32;
    // SAFETY: the handle is open, and `length` holds the size of `path`, which outlives the call.
    let ok = unsafe { QueryFullProcessImageNameW(handle.0, 0, path.as_mut_ptr(), &mut length) };
    (ok != 0).then(|| String::from_utf16_lossy(&path[..length as usize]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use Front::{FoxNotes, Other, Snipper};

    /// Runs one look per entry, `TICK` apart, and gives the ending with the look it came at.
    fn run(looks: &[(bool, Front)]) -> Option<(usize, Ending)> {
        let mut watch = Watch::default();
        looks.iter().enumerate().find_map(|(i, (picture, front))| {
            let ending = watch.step(TICK * i as u32, *picture, *front)?;
            Some((i, ending))
        })
    }

    #[test]
    fn a_new_picture_ends_it_at_once() {
        assert_eq!(
            run(&[(false, Snipper), (true, Snipper)]),
            Some((1, Ending::Picture))
        );
        // Also when it arrives after the overlay has gone.
        assert_eq!(
            run(&[(false, Snipper), (false, Other), (true, Other)]),
            Some((2, Ending::Picture))
        );
    }

    #[test]
    fn a_closed_overlay_is_a_cancel_after_the_grace() {
        let mut looks = vec![(false, Other), (false, Snipper)];
        looks.extend([(false, Other); 8]);
        assert_eq!(run(&looks), None, "a picture may still come");
        looks.push((false, Other));
        assert_eq!(run(&looks), Some((10, Ending::Cancelled)));
        // A picture on the last look still counts.
        looks[10] = (true, Other);
        assert_eq!(run(&looks), Some((10, Ending::Picture)));
    }

    #[test]
    fn the_overlay_coming_back_starts_the_grace_again() {
        let mut looks = vec![(false, Snipper)];
        looks.extend([(false, Other); 7]);
        looks.push((false, Snipper));
        looks.extend([(false, Other); 8]);
        assert_eq!(run(&looks), None);
    }

    #[test]
    fn coming_back_to_foxnotes_gives_up_after_the_grace() {
        // Still in front while it minimises: that is not coming back.
        assert_eq!(run(&[(false, FoxNotes); 20]), None);
        let mut looks = vec![(false, FoxNotes), (false, Other)];
        looks.extend([(false, FoxNotes); 9]);
        assert_eq!(run(&looks), Some((10, Ending::CameBack)));
    }

    #[test]
    fn it_gives_up_after_a_minute() {
        for front in [Snipper, Other] {
            let looks = [(false, front); 302];
            assert_eq!(run(&looks), Some((300, Ending::TimedOut)));
        }
    }

    #[test]
    fn the_overlay_is_known_by_its_program() {
        assert!(is_snipper(
            r"C:\Program Files\WindowsApps\x\SnippingTool\snippingtool.EXE"
        ));
        assert!(is_snipper(r"C:\Windows\x\ScreenClippingHost.exe"));
        assert!(!is_snipper(r"C:\SnippingTool.exe\notepad.exe"));
        assert!(!is_snipper(""));
    }

    #[test]
    fn a_process_path_can_be_read() {
        let own = std::env::current_exe().unwrap();
        let path = exe_path(std::process::id()).unwrap();
        assert!(path.eq_ignore_ascii_case(&own.to_string_lossy()));
        assert_eq!(exe_path(0), None);
    }
}
