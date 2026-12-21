//! Shake to undo: a hard shake of the mouse right after a paste takes it back.
//!
//! For [`WINDOW`] after a paste, the pointer is sampled. A shake is several
//! fast, wide left-right swings; ordinary moves, drags and scrolling are not.
//! Then, if the user selected some text, only that is deleted (Backspace);
//! otherwise the paste is undone (Ctrl+Z).

use std::time::Duration;

/// How long after a paste a shake counts.
const WINDOW: Duration = Duration::from_secs(10);
/// Swings shorter than this, in pixels, are ordinary hand movement.
const MIN_SWING: i32 = 90;
/// Direction changes needed, all within [`SHAKE_TIME`].
const REVERSALS: usize = 5;
const SHAKE_TIME: Duration = Duration::from_millis(1000);

/// Counts the left-right swings of the pointer and says when they add up to
/// a shake. Fed one horizontal position at a time.
#[derive(Default)]
struct ShakeDetector {
    /// Furthest point of the current swing.
    extreme: Option<i32>,
    /// +1 moving right, -1 moving left, 0 not yet known.
    direction: i32,
    /// When each recent swing turned around.
    reversals: Vec<Duration>,
}

impl ShakeDetector {
    fn reset(&mut self) {
        *self = Self::default();
    }

    /// `at` is the time since watching began. True once it's a shake.
    fn feed(&mut self, x: i32, at: Duration) -> bool {
        let Some(extreme) = self.extreme else {
            self.extreme = Some(x);
            return false;
        };
        let moved = x - extreme;
        if moved.signum() == self.direction || self.direction == 0 && moved.abs() >= MIN_SWING {
            // Still going the same way: the swing gets longer.
            if moved != 0 {
                self.direction = moved.signum();
                self.extreme = Some(x);
            }
        } else if moved.abs() >= MIN_SWING {
            // Came back far enough: that swing is over.
            self.direction = moved.signum();
            self.extreme = Some(x);
            self.reversals.push(at);
        }
        self.reversals
            .retain(|&turned| at.saturating_sub(turned) <= SHAKE_TIME);
        self.reversals.len() >= REVERSALS
    }
}

#[cfg(target_os = "windows")]
pub use windows_impl::{finish, start};

#[cfg(target_os = "windows")]
mod windows_impl {
    use super::{ShakeDetector, WINDOW};
    use crate::paste_target::start_automation;
    use log::{info, warn};
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::thread;
    use std::time::{Duration, Instant};
    use windows::Win32::Foundation::POINT;
    use windows::Win32::System::Com::CoUninitialize;
    use windows::Win32::UI::Accessibility::{IUIAutomationTextPattern, UIA_TextPatternId};
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS,
        KEYEVENTF_KEYUP, VIRTUAL_KEY, VK_BACK, VK_CONTROL, VK_LBUTTON, VK_RBUTTON, VK_Z,
    };
    use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, GetForegroundWindow};

    /// Goes up with every paste and dictation; a watch ends when it's stale.
    static LATEST: AtomicU64 = AtomicU64::new(0);

    /// Stops watching for a shake. Call when a new dictation starts.
    pub fn finish() {
        LATEST.fetch_add(1, Ordering::SeqCst);
    }

    /// Watches for a shake after a paste into the window in front.
    pub fn start() {
        let id = LATEST.fetch_add(1, Ordering::SeqCst) + 1;
        // A plain number: window handles can't cross threads.
        // SAFETY: no preconditions.
        let window = unsafe { GetForegroundWindow() }.0 as isize;
        let started = thread::Builder::new()
            .name("shake-undo".into())
            .spawn(move || {
                let began = Instant::now();
                let mut detector = ShakeDetector::default();
                while began.elapsed() < WINDOW && LATEST.load(Ordering::SeqCst) == id {
                    thread::sleep(Duration::from_millis(10));
                    let mut point = POINT::default();
                    // SAFETY: `point` is a valid out pointer.
                    if unsafe { GetCursorPos(&mut point) }.is_err() {
                        continue;
                    }
                    // Selecting or dragging moves the mouse too.
                    if is_down(VK_LBUTTON) || is_down(VK_RBUTTON) {
                        detector.reset();
                        continue;
                    }
                    if detector.feed(point.x, began.elapsed()) {
                        // SAFETY: no preconditions.
                        if unsafe { GetForegroundWindow() }.0 as isize == window {
                            take_back();
                        } else {
                            info!("[shake-undo] shaken, but in another window; ignored");
                        }
                        return;
                    }
                }
            });
        if let Err(e) = started {
            warn!("[shake-undo] couldn't start watching: {e}");
        }
    }

    fn is_down(key: VIRTUAL_KEY) -> bool {
        // SAFETY: no preconditions.
        unsafe { GetAsyncKeyState(key.0 as i32) < 0 }
    }

    fn take_back() {
        crate::paste_target::release_modifiers();
        if has_selection() {
            info!("[shake-undo] deleting the selection");
            send(&[(VK_BACK, false), (VK_BACK, true)]);
        } else {
            info!("[shake-undo] undoing the paste");
            send(&[
                (VK_CONTROL, false),
                (VK_Z, false),
                (VK_Z, true),
                (VK_CONTROL, true),
            ]);
        }
    }

    /// Whether the focused text box has text selected.
    fn has_selection() -> bool {
        // SAFETY: COM is set up by `start_automation` on this thread, and the
        // objects are dropped before `CoUninitialize`.
        unsafe {
            let selected = (|| {
                let automation = start_automation().ok()?;
                let element = automation.GetFocusedElement().ok()?;
                let text: IUIAutomationTextPattern =
                    element.GetCurrentPatternAs(UIA_TextPatternId).ok()?;
                let ranges = text.GetSelection().ok()?;
                for i in 0..ranges.Length().ok()? {
                    let range = ranges.GetElement(i).ok()?;
                    if !range.GetText(1).ok()?.is_empty() {
                        return Some(true);
                    }
                }
                Some(false)
            })();
            CoUninitialize();
            selected.unwrap_or(false)
        }
    }

    fn send(keys: &[(VIRTUAL_KEY, bool)]) {
        let inputs: Vec<INPUT> = keys
            .iter()
            .map(|&(key, up)| INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: key,
                        dwFlags: if up {
                            KEYEVENTF_KEYUP
                        } else {
                            KEYBD_EVENT_FLAGS(0)
                        },
                        ..Default::default()
                    },
                },
            })
            .collect();
        // SAFETY: `inputs` is a valid slice and the size matches its elements.
        unsafe { SendInput(&inputs, std::mem::size_of::<INPUT>() as i32) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Feeds positions 20 ms apart; true if any of them completed a shake.
    fn shaken(path: &[i32]) -> bool {
        let mut detector = ShakeDetector::default();
        path.iter()
            .enumerate()
            .any(|(i, &x)| detector.feed(x, Duration::from_millis(20 * i as u64)))
    }

    /// `swings` trips between two points `width` apart, `steps` samples each.
    fn back_and_forth(swings: usize, width: i32, steps: i32) -> Vec<i32> {
        let mut path = vec![500];
        for swing in 0..swings {
            let (from, to) = if swing % 2 == 0 {
                (500, 500 + width)
            } else {
                (500 + width, 500)
            };
            path.extend((1..=steps).map(|s| from + (to - from) * s / steps));
        }
        path
    }

    #[test]
    fn a_fast_wide_shake_counts() {
        assert!(shaken(&back_and_forth(7, 200, 3)));
    }

    #[test]
    fn small_wobbles_do_not() {
        assert!(!shaken(&back_and_forth(20, 60, 2)));
    }

    #[test]
    fn slow_back_and_forth_does_not() {
        // Seven wide swings, but over several seconds.
        assert!(!shaken(&back_and_forth(7, 300, 30)));
    }

    #[test]
    fn moving_across_the_screen_does_not() {
        let path: Vec<i32> = (0..200).map(|i| i * 15).collect();
        assert!(!shaken(&path));
    }
}
