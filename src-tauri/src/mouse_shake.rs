//! Mouse shake: do something by shaking the mouse left and right.
//!
//! There are two slots, each with an action the user picks: one for the first
//! [`AFTER_PASTE`] after Lanty pasted something, one for any other time. While
//! either is in use, one thread samples the pointer. A shake is several fast,
//! wide swings; ordinary moves, drags and selecting text are not.

#![cfg_attr(not(target_os = "windows"), allow(dead_code))]

use crate::settings::{ShakeAction, ShakeStrength};
use std::time::Duration;

/// How long after a paste the "right after a paste" action applies.
const AFTER_PASTE: Duration = Duration::from_secs(10);

/// What counts as a shake.
#[derive(Clone, Copy)]
struct Threshold {
    /// Swings shorter than this, in pixels, are ordinary hand movement.
    min_swing: i32,
    /// Direction changes needed, all within `within`.
    reversals: usize,
    within: Duration,
}

impl From<ShakeStrength> for Threshold {
    fn from(strength: ShakeStrength) -> Self {
        let (min_swing, reversals, within) = match strength {
            ShakeStrength::Gentle => (55, 4, 1000),
            ShakeStrength::Normal => (90, 5, 1000),
            ShakeStrength::Hard => (150, 6, 1000),
        };
        Self {
            min_swing,
            reversals,
            within: Duration::from_millis(within),
        }
    }
}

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
    fn feed(&mut self, x: i32, at: Duration, threshold: Threshold) -> bool {
        let Some(extreme) = self.extreme else {
            self.extreme = Some(x);
            return false;
        };
        let moved = x - extreme;
        let far = moved.abs() >= threshold.min_swing;
        if moved.signum() == self.direction || self.direction == 0 && far {
            // Still going the same way: the swing gets longer.
            if moved != 0 {
                self.direction = moved.signum();
                self.extreme = Some(x);
            }
        } else if far {
            // Came back far enough: that swing is over.
            self.direction = moved.signum();
            self.extreme = Some(x);
            self.reversals.push(at);
        }
        self.reversals
            .retain(|&turned| at.saturating_sub(turned) <= threshold.within);
        self.reversals.len() >= threshold.reversals
    }
}

/// Which slot a shake belongs to. `since_paste` is `None` when the last paste
/// went into another window, was taken back already, or never happened.
fn is_after_paste(after_paste: ShakeAction, since_paste: Option<Duration>) -> bool {
    after_paste != ShakeAction::None && since_paste.is_some_and(|since| since <= AFTER_PASTE)
}

#[cfg(target_os = "windows")]
pub use windows_impl::{check_shortcut, configure, dictation_started, pasted};

#[cfg(target_os = "windows")]
mod windows_impl {
    use super::{is_after_paste, ShakeDetector, Threshold};
    use crate::clipboard::PasteOutcome;
    use crate::managers::audio::AudioRecordingManager;
    use crate::notices::{self, Notice, NoticeCode, NoticeSource};
    use crate::paste_target::start_automation;
    use crate::settings::{get_settings, ShakeAction};
    use handy_keys::{Hotkey, Key, Modifiers};
    use log::{info, warn};
    use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
    use std::thread;
    use std::time::{Duration, Instant};
    use tauri::{AppHandle, Manager};
    use windows::Win32::Foundation::POINT;
    use windows::Win32::System::Com::CoUninitialize;
    use windows::Win32::UI::Accessibility::{IUIAutomationTextPattern, UIA_TextPatternId};
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    use windows::Win32::UI::Shell::{SHQueryUserNotificationState, QUNS_RUNNING_D3D_FULL_SCREEN};
    use windows::Win32::UI::WindowsAndMessaging::{
        GetCursorInfo, GetCursorPos, GetForegroundWindow, CURSORINFO, CURSOR_SHOWING,
    };

    /// After a shake, the pointer has to rest this long before the next one
    /// counts. Otherwise one long shake would act twice.
    const REST: Duration = Duration::from_millis(500);
    /// How long an action's key stays down. Some apps miss shorter taps.
    const KEY_HOLD: Duration = Duration::from_millis(30);

    #[derive(Clone)]
    struct Config {
        after_paste: ShakeAction,
        anytime: ShakeAction,
        after_paste_shortcut: String,
        anytime_shortcut: String,
        threshold: Threshold,
    }

    struct State {
        /// `None` while no action is set: the watcher stops.
        config: Option<Config>,
        watching: bool,
        /// When and into which window Lanty last pasted.
        last_paste: Option<(Instant, isize)>,
    }

    static STATE: Mutex<State> = Mutex::new(State {
        config: None,
        watching: false,
        last_paste: None,
    });

    fn state() -> MutexGuard<'static, State> {
        STATE.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The window in front, as a number: window handles can't cross threads.
    fn front_window() -> isize {
        // SAFETY: no preconditions.
        unsafe { GetForegroundWindow() }.0 as isize
    }

    /// Takes over the current settings. Call at startup and when they change.
    pub fn configure(app: &AppHandle) {
        let settings = get_settings(app);
        let used = settings.shake_after_paste != ShakeAction::None
            || settings.shake_anytime != ShakeAction::None;
        let mut state = state();
        state.config = used.then(|| Config {
            after_paste: settings.shake_after_paste,
            anytime: settings.shake_anytime,
            after_paste_shortcut: settings.shake_after_paste_shortcut,
            anytime_shortcut: settings.shake_anytime_shortcut,
            threshold: settings.shake_strength.into(),
        });
        if used && !state.watching {
            let app = app.clone();
            let started = thread::Builder::new()
                .name("mouse-shake".into())
                .spawn(move || watch(app));
            match started {
                Ok(_) => state.watching = true,
                Err(e) => warn!("[mouse-shake] couldn't start watching: {e}"),
            }
        }
    }

    /// Lanty just pasted into the window in front.
    pub fn pasted() {
        state().last_paste = Some((Instant::now(), front_window()));
    }

    /// The previous paste is history once the user talks again.
    pub fn dictation_started() {
        state().last_paste = None;
    }

    fn watch(app: AppHandle) {
        info!("[mouse-shake] watching");
        let began = Instant::now();
        let mut detector = ShakeDetector::default();
        let mut last = POINT::default();
        let mut moved_at = Instant::now();
        // False from a shake until the pointer has rested.
        let mut ready = true;
        loop {
            // Look less often while the pointer is still.
            let still = moved_at.elapsed() > Duration::from_secs(1);
            thread::sleep(Duration::from_millis(if still { 40 } else { 10 }));

            let threshold = {
                let mut state = state();
                match &state.config {
                    Some(config) => config.threshold,
                    None => {
                        state.watching = false;
                        info!("[mouse-shake] stopped watching");
                        return;
                    }
                }
            };
            let mut point = POINT::default();
            // SAFETY: `point` is a valid out pointer.
            if unsafe { GetCursorPos(&mut point) }.is_err() {
                continue;
            }
            if point != last {
                last = point;
                moved_at = Instant::now();
            }
            if !ready {
                ready = moved_at.elapsed() >= REST;
                continue;
            }
            // Selecting or dragging moves the mouse too.
            if is_down(VK_LBUTTON) || is_down(VK_RBUTTON) || is_down(VK_MBUTTON) {
                detector.reset();
                continue;
            }
            if detector.feed(point.x, began.elapsed(), threshold) {
                detector.reset();
                ready = false;
                if in_a_game() {
                    info!("[mouse-shake] ignored: a full-screen app has the mouse");
                } else {
                    shaken(&app);
                }
            }
        }
    }

    /// Games move and hide the pointer for looking around.
    fn in_a_game() -> bool {
        let mut cursor = CURSORINFO {
            cbSize: std::mem::size_of::<CURSORINFO>() as u32,
            ..Default::default()
        };
        // SAFETY: `cursor` is a valid out pointer with its size set.
        unsafe {
            let hidden =
                GetCursorInfo(&mut cursor).is_ok() && cursor.flags.0 & CURSOR_SHOWING.0 == 0;
            hidden
                || SHQueryUserNotificationState()
                    .is_ok_and(|state| state == QUNS_RUNNING_D3D_FULL_SCREEN)
        }
    }

    fn shaken(app: &AppHandle) {
        let (action, shortcut) = {
            let mut state = state();
            let Some(config) = state.config.clone() else {
                return;
            };
            let window = front_window();
            let since_paste = state
                .last_paste
                .filter(|(_, pasted_into)| *pasted_into == window)
                .map(|(at, _)| at.elapsed());
            if is_after_paste(config.after_paste, since_paste) {
                // Once per paste: a second shake is a new wish.
                state.last_paste = None;
                (config.after_paste, config.after_paste_shortcut)
            } else {
                (config.anytime, config.anytime_shortcut)
            }
        };
        if action == ShakeAction::None {
            return;
        }
        info!("[mouse-shake] shaken: {action:?}");
        if action == ShakeAction::PasteLast {
            paste_last(app);
            return;
        }
        crate::paste_target::release_modifiers();
        let ctrl = |key| tap(&[(VK_CONTROL, false)], Some((key, false)));
        let key = |key, extended| tap(&[], Some((key, extended)));
        match action {
            // With text selected, only that goes: undoing more would surprise.
            ShakeAction::Undo if has_selection() => key(VK_BACK, false),
            ShakeAction::Undo => ctrl(VK_Z),
            ShakeAction::Backspace => key(VK_BACK, false),
            ShakeAction::Delete => key(VK_DELETE, true),
            ShakeAction::Paste => ctrl(VK_V),
            ShakeAction::Shortcut => match parse(&shortcut) {
                Ok((modifiers, key)) => tap(&modifiers, key),
                Err(e) => warn!("[mouse-shake] {e}"),
            },
            ShakeAction::None | ShakeAction::PasteLast => {}
        }
    }

    /// Pastes the last dictation again, as if it had just been spoken.
    fn paste_last(app: &AppHandle) {
        if app.state::<Arc<AudioRecordingManager>>().is_recording() {
            info!("[mouse-shake] ignored: a dictation is running");
            return;
        }
        let Some(text) = crate::tray::last_transcript(app) else {
            return;
        };
        if get_settings(app).smart_paste {
            crate::paste_target::capture();
        }
        match crate::clipboard::paste(text, app.clone()) {
            Ok(PasteOutcome::Pasted) => {}
            Ok(outcome) => {
                let code = match outcome {
                    PasteOutcome::Blocked => NoticeCode::PasteBlockedElevated,
                    _ => NoticeCode::PasteLeftOnClipboard,
                };
                notices::raise(app, Notice::new(code, NoticeSource::Dictation));
            }
            Err(e) => {
                warn!("[mouse-shake] pasting failed: {e}");
                notices::raise(
                    app,
                    Notice::new(NoticeCode::PasteFailed, NoticeSource::Dictation),
                );
            }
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

    fn is_down(key: VIRTUAL_KEY) -> bool {
        // SAFETY: no preconditions.
        unsafe { GetAsyncKeyState(key.0 as i32) < 0 }
    }

    /// A key and whether it's an "extended" one, as Windows calls the keys
    /// that were added next to an existing one.
    type KeyCode = (VIRTUAL_KEY, bool);

    /// Whether a shake can press `shortcut`.
    pub fn check_shortcut(shortcut: &str) -> Result<(), String> {
        parse(shortcut).map(|_| ())
    }

    fn parse(shortcut: &str) -> Result<(Vec<KeyCode>, Option<KeyCode>), String> {
        let hotkey: Hotkey = shortcut
            .parse()
            .map_err(|e| format!("Invalid shortcut '{shortcut}': {e}"))?;
        // Either side will do unless the right one was asked for.
        let modifiers = [
            (Modifiers::CTRL_LEFT, (VK_LCONTROL, false)),
            (Modifiers::CTRL_RIGHT, (VK_RCONTROL, true)),
            (Modifiers::OPT_LEFT, (VK_LMENU, false)),
            (Modifiers::OPT_RIGHT, (VK_RMENU, true)),
            (Modifiers::SHIFT_LEFT, (VK_LSHIFT, false)),
            (Modifiers::SHIFT_RIGHT, (VK_RSHIFT, false)),
            (Modifiers::CMD_LEFT, (VK_LWIN, true)),
            (Modifiers::CMD_RIGHT, (VK_RWIN, true)),
        ];
        let mut keys = Vec::new();
        for pair in modifiers.chunks(2) {
            if let Some((_, key)) = pair.iter().find(|(m, _)| hotkey.modifiers.contains(*m)) {
                keys.push(*key);
            }
        }
        let key = match hotkey.key {
            None if keys.is_empty() => return Err(format!("'{shortcut}' has no key to press")),
            None => None,
            Some(key) => Some(
                key_code(key)
                    .ok_or_else(|| format!("Lanty can't press the key in '{shortcut}'"))?,
            ),
        };
        Ok((keys, key))
    }

    fn key_code(key: Key) -> Option<KeyCode> {
        // Punctuation is named by its place on the keyboard, so ask Windows
        // which key that is in the user's layout.
        let place = |scan_code: u32| {
            // SAFETY: no preconditions.
            let key = unsafe { MapVirtualKeyW(scan_code, MAPVK_VSC_TO_VK) };
            (key != 0).then_some((VIRTUAL_KEY(key as u16), false))
        };
        let plain = |code: u16| Some((VIRTUAL_KEY(code), false));
        let extended = |key: VIRTUAL_KEY| Some((key, true));
        // Letters, digits and function keys are named "A", "Num1" and "F5".
        let name = format!("{key:?}");
        if let [letter @ b'A'..=b'Z'] = name.as_bytes() {
            return plain(u16::from(*letter));
        }
        if let Some(digit) = name.strip_prefix("Num").and_then(|n| n.parse::<u16>().ok()) {
            return plain(u16::from(b'0') + digit);
        }
        if let Some(digit) = name
            .strip_prefix("Keypad")
            .and_then(|n| n.parse::<u16>().ok())
        {
            return plain(VK_NUMPAD0.0 + digit);
        }
        if let Some(number) = name.strip_prefix('F').and_then(|n| n.parse::<u16>().ok()) {
            return plain(VK_F1.0 + number - 1);
        }
        match key {
            Key::Space => plain(VK_SPACE.0),
            Key::Return => plain(VK_RETURN.0),
            Key::KeypadEnter => extended(VK_RETURN),
            Key::Tab => plain(VK_TAB.0),
            Key::Escape => plain(VK_ESCAPE.0),
            // Named as on a Mac, where "delete" is Backspace.
            Key::Delete => plain(VK_BACK.0),
            Key::ForwardDelete => extended(VK_DELETE),
            Key::Insert => extended(VK_INSERT),
            Key::Home => extended(VK_HOME),
            Key::End => extended(VK_END),
            Key::PageUp => extended(VK_PRIOR),
            Key::PageDown => extended(VK_NEXT),
            Key::LeftArrow => extended(VK_LEFT),
            Key::RightArrow => extended(VK_RIGHT),
            Key::UpArrow => extended(VK_UP),
            Key::DownArrow => extended(VK_DOWN),
            Key::PlayPause => extended(VK_MEDIA_PLAY_PAUSE),
            Key::Stop => extended(VK_MEDIA_STOP),
            Key::PrevTrack => extended(VK_MEDIA_PREV_TRACK),
            Key::NextTrack => extended(VK_MEDIA_NEXT_TRACK),
            Key::PrintScreen => extended(VK_SNAPSHOT),
            Key::ContextMenu => extended(VK_APPS),
            Key::KeypadDecimal => plain(VK_DECIMAL.0),
            Key::KeypadMultiply => plain(VK_MULTIPLY.0),
            Key::KeypadPlus => plain(VK_ADD.0),
            Key::KeypadMinus => plain(VK_SUBTRACT.0),
            Key::KeypadDivide => extended(VK_DIVIDE),
            Key::Grave => place(0x29),
            Key::Minus => place(0x0C),
            Key::Equal => place(0x0D),
            Key::LeftBracket => place(0x1A),
            Key::RightBracket => place(0x1B),
            Key::Backslash => place(0x2B),
            Key::Semicolon => place(0x27),
            Key::Quote => place(0x28),
            Key::Comma => place(0x33),
            Key::Period => place(0x34),
            Key::Slash => place(0x35),
            Key::Section => place(0x56),
            // Locks, mouse buttons and the like.
            _ => None,
        }
    }

    /// Presses `modifiers`, taps `key`, and lets go again.
    fn tap(modifiers: &[KeyCode], key: Option<KeyCode>) {
        let down: Vec<_> = modifiers.iter().copied().chain(key).collect();
        send(down.iter().map(|k| input(*k, false)).collect());
        thread::sleep(KEY_HOLD);
        send(down.iter().rev().map(|k| input(*k, true)).collect());
    }

    fn input((key, extended): KeyCode, up: bool) -> INPUT {
        let mut flags = KEYBD_EVENT_FLAGS(0);
        if extended {
            flags |= KEYEVENTF_EXTENDEDKEY;
        }
        if up {
            flags |= KEYEVENTF_KEYUP;
        }
        // Some apps, and Lanty's own shortcuts, go by the key's place.
        // SAFETY: no preconditions.
        let scan_code = unsafe { MapVirtualKeyW(u32::from(key.0), MAPVK_VK_TO_VSC) };
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: key,
                    wScan: scan_code as u16,
                    dwFlags: flags,
                    ..Default::default()
                },
            },
        }
    }

    fn send(inputs: Vec<INPUT>) {
        // SAFETY: `inputs` is a valid slice and the size matches its elements.
        let sent = unsafe { SendInput(&inputs, std::mem::size_of::<INPUT>() as i32) };
        if sent as usize != inputs.len() {
            warn!("[mouse-shake] Windows refused the key press");
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        fn codes(shortcut: &str) -> (Vec<u16>, Option<u16>) {
            let (modifiers, key) = parse(shortcut).unwrap();
            (
                modifiers.iter().map(|(key, _)| key.0).collect(),
                key.map(|(key, _)| key.0),
            )
        }

        #[test]
        fn shortcuts_become_the_right_keys() {
            assert_eq!(codes("ctrl+v"), (vec![VK_LCONTROL.0], Some(0x56)));
            assert_eq!(
                codes("ctrl+shift+f12"),
                (vec![VK_LCONTROL.0, VK_LSHIFT.0], Some(VK_F12.0))
            );
            assert_eq!(codes("alt_left+5"), (vec![VK_LMENU.0], Some(0x35)));
            assert_eq!(codes("f").1, Some(0x46));
            assert_eq!(codes("space").1, Some(VK_SPACE.0));
            assert_eq!(codes("backspace").1, Some(VK_BACK.0));
        }

        #[test]
        fn shortcuts_that_cannot_be_pressed_are_refused() {
            for bad in ["", "nonsense+x", "capslock"] {
                assert!(check_shortcut(bad).is_err(), "{bad:?}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Feeds positions 20 ms apart; true if any of them completed a shake.
    fn shaken(path: &[i32], strength: ShakeStrength) -> bool {
        let mut detector = ShakeDetector::default();
        path.iter()
            .enumerate()
            .any(|(i, &x)| detector.feed(x, Duration::from_millis(20 * i as u64), strength.into()))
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
    fn a_fast_wide_shake_counts_at_every_strength() {
        for strength in [
            ShakeStrength::Gentle,
            ShakeStrength::Normal,
            ShakeStrength::Hard,
        ] {
            assert!(shaken(&back_and_forth(8, 220, 3), strength), "{strength:?}");
        }
    }

    #[test]
    fn strength_decides_how_wide_the_swings_must_be() {
        let small = back_and_forth(8, 70, 3);
        assert!(shaken(&small, ShakeStrength::Gentle));
        assert!(!shaken(&small, ShakeStrength::Normal));
        let medium = back_and_forth(8, 120, 3);
        assert!(shaken(&medium, ShakeStrength::Normal));
        assert!(!shaken(&medium, ShakeStrength::Hard));
    }

    #[test]
    fn ordinary_movement_never_counts() {
        let across: Vec<i32> = (0..200).map(|i| i * 15).collect();
        for path in [
            across,
            back_and_forth(20, 40, 2),
            // Seven wide swings, but over several seconds.
            back_and_forth(7, 300, 30),
        ] {
            assert!(!shaken(&path, ShakeStrength::Gentle));
        }
    }

    #[test]
    fn the_paste_slot_applies_only_right_after_a_paste() {
        let seconds = |s| Some(Duration::from_secs(s));
        assert!(is_after_paste(ShakeAction::Undo, seconds(3)));
        assert!(!is_after_paste(ShakeAction::Undo, seconds(11)));
        assert!(!is_after_paste(ShakeAction::Undo, None));
        // An empty slot leaves the shake to the other one.
        assert!(!is_after_paste(ShakeAction::None, seconds(3)));
    }
}
