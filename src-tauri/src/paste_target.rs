//! Smart paste: put the transcript in the text box the user means.
//!
//! A paste is only a keystroke, so it lands wherever the keyboard focus happens
//! to be once transcription is done. Several seconds may have passed since the
//! user started talking, and a stray click, a popup or a page redraw is enough
//! for the focus to be on something that takes no text.
//!
//! So Lanty remembers the focused text box when dictation starts ([`capture`])
//! and checks again right before pasting ([`prepare`]):
//!
//! 1. A text box is focused now: paste there. The user's latest choice wins.
//! 2. Otherwise, go back to where dictation started, if that may take text.
//! 3. Otherwise, use the text box under the mouse pointer.
//! 4. Otherwise, say so. The caller keeps the transcript on the clipboard.
//!
//! What counts as a text box comes from UI Automation, the Windows
//! accessibility API. Apps that don't describe themselves to it (games, remote
//! desktops, some terminals) are `Unknown`, and Lanty pastes into those as is.
//!
//! UI Automation calls go to the other app's process and can be slow or hang,
//! so they all run on one worker thread and callers wait for a limited time.

/// Whether a focused control takes typed text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TextInput {
    Yes,
    No,
    /// The app doesn't say. Never treated as a reason to not paste.
    Unknown,
}

/// What is known when it's time to paste.
#[derive(Clone, Copy, Debug)]
struct Situation {
    now: TextInput,
    /// `Unknown` when nothing was captured.
    at_start: TextInput,
    same_element: bool,
    same_window: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Plan {
    /// Paste where the focus is.
    Stay,
    /// Return to the text box dictation started in.
    GoBack,
    /// Nothing to go back to: look for a text box under the mouse pointer.
    TryPointer,
}

fn plan(s: Situation) -> Plan {
    if s.now == TextInput::Yes {
        return Plan::Stay;
    }
    if s.same_element {
        // The focus never moved, so there is nowhere else to go back to.
        return match s.now {
            TextInput::No => Plan::TryPointer,
            _ => Plan::Stay,
        };
    }
    match (s.at_start, s.now) {
        // Also for an app that doesn't describe itself: the user chose to talk
        // there, and what's focused now certainly takes no text.
        (TextInput::Yes | TextInput::Unknown, TextInput::No) => Plan::GoBack,
        // The app described its text box a moment ago, so something it can't
        // describe is most likely not one. In another window that says
        // nothing: the user may have switched to a terminal on purpose.
        (TextInput::Yes, _) if s.same_window => Plan::GoBack,
        (_, TextInput::No) => Plan::TryPointer,
        _ => Plan::Stay,
    }
}

/// Where the paste is going to land.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// The focused control, untouched.
    Focused,
    /// The text box dictation started in, focused again.
    Returned,
    /// The text box under the mouse pointer, now focused.
    Pointer,
    /// Nothing that takes text was found.
    NoTextBox,
}

#[cfg(target_os = "windows")]
pub use windows_impl::{capture, fit_to_surroundings, prepare, release_modifiers};
#[cfg(target_os = "windows")]
pub(crate) use windows_impl::{same, start_automation};

#[cfg(target_os = "windows")]
mod windows_impl {
    use super::{plan, Plan, Situation, Target, TextInput};
    use crate::correction_watch::Dictionary;
    use crate::smart_spacing::Surroundings;
    use log::{debug, info, warn};
    use std::cell::OnceCell;
    use std::sync::mpsc::{self, Receiver, Sender};
    use std::sync::Mutex;
    use std::thread;
    use std::time::{Duration, Instant};
    use windows::core::{Interface, BOOL};
    use windows::Win32::Foundation::{HWND, POINT};
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
    };
    use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
    use windows::Win32::System::Variant::VT_BOOL;
    use windows::Win32::UI::Accessibility::*;
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS,
        KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, VIRTUAL_KEY, VK_LCONTROL, VK_LMENU, VK_LSHIFT,
        VK_LWIN, VK_RCONTROL, VK_RMENU, VK_RSHIFT, VK_RWIN,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        BringWindowToTop, GetAncestor, GetClassNameW, GetCursorPos, GetForegroundWindow,
        GetGUIThreadInfo, GetWindowLongW, GetWindowThreadProcessId, IsIconic, IsWindow,
        PeekMessageW, SetForegroundWindow, ShowWindow, GA_ROOT, GUITHREADINFO, GWL_STYLE, MSG,
        PM_NOREMOVE, SW_RESTORE,
    };

    /// Longest a paste waits for the checks before going ahead without them.
    const PREPARE_TIMEOUT: Duration = Duration::from_millis(1500);
    /// Longest a paste waits to learn what's around the cursor.
    const FIT_TIMEOUT: Duration = Duration::from_millis(800);
    /// Longest a single question to another app may take.
    const APP_TIMEOUT_MS: u32 = 400;
    /// How long the user gets to let go of the shortcut's modifier keys.
    const MODIFIER_GRACE: Duration = Duration::from_millis(400);
    /// An unassigned key. Pressed between Alt or Win going down and up, it
    /// stops Windows from opening the app's menu bar or the Start menu.
    const MENU_MASK: VIRTUAL_KEY = VIRTUAL_KEY(0xE8);

    enum Request {
        Capture,
        Prepare(Sender<Target>),
        Fit(String, Sender<String>),
    }

    static WORKER: Mutex<Option<Sender<Request>>> = Mutex::new(None);

    /// Hands `request` to the worker, starting it when needed.
    fn send(request: Request) -> bool {
        let mut slot = WORKER.lock().unwrap_or_else(|e| e.into_inner());
        let request = match slot.as_ref() {
            Some(worker) => match worker.send(request) {
                Ok(()) => return true,
                Err(mpsc::SendError(request)) => request,
            },
            None => request,
        };
        let (tx, rx) = mpsc::channel();
        let started = thread::Builder::new()
            .name("paste-target".into())
            .spawn(move || run_worker(rx));
        if let Err(e) = started {
            warn!("[smart-paste] couldn't start the worker: {e}");
            return false;
        }
        let sent = tx.send(request).is_ok();
        *slot = Some(tx);
        sent
    }

    /// Remembers the focused text box. Call when dictation starts; returns
    /// right away.
    pub fn capture() {
        send(Request::Capture);
    }

    /// Makes sure the focus is on a text box, if there is one to be found.
    /// Call right before pasting, off the main thread.
    pub fn prepare() -> Target {
        let (tx, rx) = mpsc::channel();
        if !send(Request::Prepare(tx)) {
            return Target::Focused;
        }
        rx.recv_timeout(PREPARE_TIMEOUT).unwrap_or_else(|_| {
            warn!("[smart-paste] the focused app didn't answer in time; pasting as is");
            // Don't let the stuck request hold up the next dictation.
            *WORKER.lock().unwrap_or_else(|e| e.into_inner()) = None;
            Target::Focused
        })
    }

    /// `text` with spaces, capital and period fitting the text around the
    /// cursor; unchanged when that can't be read. Call after [`prepare`], off
    /// the main thread.
    pub fn fit_to_surroundings(text: String) -> String {
        let (tx, rx) = mpsc::channel();
        if !send(Request::Fit(text.clone(), tx)) {
            return text;
        }
        rx.recv_timeout(FIT_TIMEOUT).unwrap_or_else(|_| {
            warn!("[smart-spacing] the app didn't tell what's around the cursor in time");
            *WORKER.lock().unwrap_or_else(|e| e.into_inner()) = None;
            text
        })
    }

    struct Focus {
        /// Top-level window, for bringing it back to the front.
        window: HWND,
        element: Option<IUIAutomationElement>,
        input: TextInput,
    }

    fn run_worker(requests: Receiver<Request>) {
        let automation = match unsafe { start_automation() } {
            Ok(automation) => automation,
            Err(e) => {
                // Requests are dropped with the channel, so `prepare` returns
                // at once and pastes go ahead as is.
                warn!("[smart-paste] UI Automation is unavailable: {e}");
                return;
            }
        };
        let mut start: Option<Focus> = None;
        for request in requests {
            match request {
                Request::Capture => {
                    let focus = unsafe { current_focus(&automation) };
                    info!(
                        "[smart-paste] dictation started; text box: {:?}",
                        focus.input
                    );
                    start = Some(focus);
                }
                Request::Prepare(reply) => {
                    let target = unsafe { choose_target(&automation, start.as_ref()) };
                    let _ = reply.send(target);
                }
                Request::Fit(text, reply) => {
                    let _ = reply.send(unsafe { fit(&automation, text) });
                }
            }
        }
    }

    unsafe fn fit(automation: &IUIAutomation, text: String) -> String {
        let began = Instant::now();
        let Some(around) = surroundings(automation) else {
            debug!("[smart-spacing] can't read around the cursor");
            return text;
        };
        // Opened only if a word is in question: it takes a moment.
        let dictionary = OnceCell::new();
        let is_everyday = |word: &str| {
            dictionary
                .get_or_init(|| Dictionary::open())
                .as_ref()
                .is_some_and(|d| d.has(word))
        };
        let fitted = crate::smart_spacing::fit(&text, &around, &is_everyday);
        info!(
            "[smart-spacing] adjusted: {} in {:?}",
            fitted != text,
            began.elapsed()
        );
        fitted
    }

    /// The text on both sides of the cursor or selection.
    unsafe fn surroundings(automation: &IUIAutomation) -> Option<Surroundings> {
        /// Enough to tell where a sentence stands.
        const REACH: i32 = 40;
        let element = automation.GetFocusedElement().ok()?;
        if element.CurrentIsPassword().is_ok_and(BOOL::as_bool) {
            return None;
        }
        // An empty box may offer its placeholder as text.
        let empty = element
            .GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)
            .and_then(|value| value.CurrentValue())
            .is_ok_and(|value| value.is_empty());
        if empty {
            return Some(Surroundings::default());
        }
        let text: IUIAutomationTextPattern = element.GetCurrentPatternAs(UIA_TextPatternId).ok()?;
        let whole = text.DocumentRange().ok()?;
        let cursor = text.GetSelection().ok()?.GetElement(0).ok()?;
        let (start, end) = (TextPatternRangeEndpoint_Start, TextPatternRangeEndpoint_End);

        let before = cursor.Clone().ok()?;
        before.MoveEndpointByRange(end, &cursor, start).ok()?;
        before
            .MoveEndpointByUnit(start, TextUnit_Character, -REACH)
            .ok()?;
        // Some apps would go on into the page around the box.
        if before.CompareEndpoints(start, &whole, start).ok()? < 0 {
            before.MoveEndpointByRange(start, &whole, start).ok()?;
        }
        let after = cursor.Clone().ok()?;
        after.MoveEndpointByRange(start, &cursor, end).ok()?;
        after
            .MoveEndpointByUnit(end, TextUnit_Character, REACH)
            .ok()?;
        if after.CompareEndpoints(end, &whole, end).ok()? > 0 {
            after.MoveEndpointByRange(end, &whole, end).ok()?;
        }

        let read = |range: &IUIAutomationTextRange| {
            let text = range.GetText(REACH * 4).ok()?.to_string();
            Some(
                text.replace("\r\n", "\n")
                    // Line breaks, and pictures or empty paragraphs.
                    .replace(['\r', '\u{b}', '\u{fffc}'], "\n")
                    .replace('\u{200b}', ""),
            )
        };
        Some(Surroundings {
            before: read(&before)?,
            after: read(&after)?,
        })
    }

    /// Also sets up COM on the calling thread.
    pub(crate) unsafe fn start_automation() -> windows::core::Result<IUIAutomation> {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        // AttachThreadInput needs this thread to have a message queue.
        let mut msg = MSG::default();
        let _ = PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE);

        let automation: IUIAutomation =
            CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
        if let Ok(limits) = automation.cast::<IUIAutomation2>() {
            let _ = limits.SetConnectionTimeout(APP_TIMEOUT_MS);
            let _ = limits.SetTransactionTimeout(APP_TIMEOUT_MS);
            // `SetFocus` below brings windows forward itself, in order.
            let _ = limits.SetAutoSetFocus(false);
        }
        Ok(automation)
    }

    unsafe fn choose_target(automation: &IUIAutomation, start: Option<&Focus>) -> Target {
        let began = Instant::now();
        let now = current_focus(automation);
        let same_element = match (start.and_then(|s| s.element.as_ref()), &now.element) {
            (Some(a), Some(b)) => same(automation, a, b),
            _ => false,
        };
        let situation = Situation {
            now: now.input,
            at_start: start.map_or(TextInput::Unknown, |s| s.input),
            same_element,
            same_window: start.is_some_and(|s| s.window == now.window),
        };
        let plan = plan(situation);

        let target = match (plan, start) {
            (Plan::GoBack, Some(start)) if go_back(automation, start) => Target::Returned,
            (Plan::Stay, _) => Target::Focused,
            // Also when the original text box is gone.
            _ if focus_under_pointer(automation) => Target::Pointer,
            _ if now.input == TextInput::No => Target::NoTextBox,
            _ => Target::Focused,
        };
        info!(
            "[smart-paste] {situation:?} -> {target:?} in {:?}",
            began.elapsed()
        );
        target
    }

    pub(crate) unsafe fn same(
        automation: &IUIAutomation,
        a: &IUIAutomationElement,
        b: &IUIAutomationElement,
    ) -> bool {
        automation
            .CompareElements(a, b)
            .map(BOOL::as_bool)
            .unwrap_or(false)
    }

    unsafe fn current_focus(automation: &IUIAutomation) -> Focus {
        let window = GetForegroundWindow();
        let element = automation.GetFocusedElement().ok();
        let mut input = element.as_ref().map_or(TextInput::Unknown, |e| classify(e));
        // The window's own answer settles what UI Automation can't.
        if input != TextInput::Yes {
            match classify_window(window) {
                TextInput::Unknown => {}
                known => input = known,
            }
        }
        Focus {
            window,
            element,
            input,
        }
    }

    /// What plain Win32 knows about the window's focused control.
    unsafe fn classify_window(window: HWND) -> TextInput {
        if window.is_invalid() {
            return TextInput::No;
        }
        match class_name(window).as_str() {
            // The desktop and the taskbar.
            "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" => {
                return TextInput::No
            }
            // Terminals take text everywhere, but describe it as read-only
            // output or not at all.
            "ConsoleWindowClass"
            | "CASCADIA_HOSTING_WINDOW_CLASS"
            | "mintty"
            | "PuTTY"
            | "org.wezfurlong.wezterm"
            | "Window Class" => return TextInput::Yes,
            _ => {}
        }
        let mut info = GUITHREADINFO {
            cbSize: std::mem::size_of::<GUITHREADINFO>() as u32,
            ..Default::default()
        };
        let thread = GetWindowThreadProcessId(window, None);
        if thread == 0 || GetGUIThreadInfo(thread, &mut info).is_err() {
            return TextInput::Unknown;
        }
        if info.hwndFocus.is_invalid() {
            return TextInput::Unknown;
        }
        let class = class_name(info.hwndFocus).to_ascii_lowercase();
        if class == "edit" || class.contains("richedit") {
            const ES_READONLY: i32 = 0x0800;
            return if GetWindowLongW(info.hwndFocus, GWL_STYLE) & ES_READONLY == 0 {
                TextInput::Yes
            } else {
                TextInput::No
            };
        }
        if class == "scintilla" {
            return TextInput::Yes;
        }
        TextInput::Unknown
    }

    unsafe fn class_name(window: HWND) -> String {
        let mut buffer = [0u16; 128];
        let len = GetClassNameW(window, &mut buffer).max(0) as usize;
        String::from_utf16_lossy(&buffer[..len])
    }

    #[allow(non_upper_case_globals)]
    unsafe fn classify(element: &IUIAutomationElement) -> TextInput {
        let Ok(kind) = element.CurrentControlType() else {
            return TextInput::Unknown;
        };
        // Text boxes hold a value that can be changed, whatever they call
        // themselves: Excel's cells are `DataItem`s, some web editors `Group`s.
        let value_read_only = element
            .GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)
            .and_then(|value| value.CurrentIsReadOnly())
            .map(BOOL::as_bool)
            .ok();
        let verdict = match kind {
            UIA_EditControlTypeId => match value_read_only {
                Some(true) => TextInput::No,
                _ => TextInput::Yes,
            },
            UIA_DocumentControlTypeId => match value_read_only {
                // A web page itself, with none of its fields focused.
                Some(true) => TextInput::No,
                Some(false) => TextInput::Yes,
                None => match document_read_only(element) {
                    Some(true) => TextInput::No,
                    Some(false) => TextInput::Yes,
                    None => TextInput::Unknown,
                },
            },
            UIA_ComboBoxControlTypeId
            | UIA_DataItemControlTypeId
            | UIA_GroupControlTypeId
            | UIA_CustomControlTypeId
            | UIA_SpinnerControlTypeId
                if value_read_only == Some(false) =>
            {
                TextInput::Yes
            }
            UIA_ButtonControlTypeId
            | UIA_SplitButtonControlTypeId
            | UIA_CheckBoxControlTypeId
            | UIA_RadioButtonControlTypeId
            | UIA_HyperlinkControlTypeId
            | UIA_ImageControlTypeId
            | UIA_ListControlTypeId
            | UIA_ListItemControlTypeId
            | UIA_DataItemControlTypeId
            | UIA_DataGridControlTypeId
            | UIA_TreeControlTypeId
            | UIA_TreeItemControlTypeId
            | UIA_TabControlTypeId
            | UIA_TabItemControlTypeId
            | UIA_MenuControlTypeId
            | UIA_MenuBarControlTypeId
            | UIA_MenuItemControlTypeId
            | UIA_ToolBarControlTypeId
            | UIA_SliderControlTypeId
            | UIA_ScrollBarControlTypeId => TextInput::No,
            // Rich web editors are often a plain `Group`: only their text says
            // that it can be edited. A read-only answer means little here,
            // since any piece of text gives it, terminals included.
            _ => match document_read_only(element) {
                Some(false) => TextInput::Yes,
                _ => TextInput::Unknown,
            },
        };
        debug!(
            "[smart-paste] control type {}, read-only value: {value_read_only:?} -> {verdict:?}",
            kind.0
        );
        verdict
    }

    /// Word processors describe their page through its text instead of a value.
    unsafe fn document_read_only(element: &IUIAutomationElement) -> Option<bool> {
        let text: IUIAutomationTextPattern = element.GetCurrentPatternAs(UIA_TextPatternId).ok()?;
        let read_only = text
            .DocumentRange()
            .ok()?
            .GetAttributeValue(UIA_IsReadOnlyAttributeId)
            .ok()?;
        // Anything but a plain yes or no means "mixed" or "not supported".
        if read_only.vt() != VT_BOOL {
            return None;
        }
        bool::try_from(&read_only).ok()
    }

    /// Focuses the text box dictation started in. `false` if it's gone.
    unsafe fn go_back(automation: &IUIAutomation, start: &Focus) -> bool {
        let Some(element) = start.element.as_ref() else {
            return false;
        };
        if !IsWindow(Some(start.window)).as_bool() || !bring_to_front(start.window) {
            info!("[smart-paste] couldn't return to the original window");
            return false;
        }
        focus_element(automation, element)
    }

    /// Focuses the text box under the mouse pointer, if there is one.
    unsafe fn focus_under_pointer(automation: &IUIAutomation) -> bool {
        let mut point = POINT::default();
        if GetCursorPos(&mut point).is_err() {
            return false;
        }
        let Ok(element) = automation.ElementFromPoint(point) else {
            return false;
        };
        if classify(&element) != TextInput::Yes {
            return false;
        }
        let window = windows::Win32::UI::WindowsAndMessaging::WindowFromPoint(point);
        let window = GetAncestor(window, GA_ROOT);
        !window.is_invalid() && bring_to_front(window) && focus_element(automation, &element)
    }

    unsafe fn focus_element(automation: &IUIAutomation, element: &IUIAutomationElement) -> bool {
        for attempt in 0..4 {
            // Often focused already: apps restore their own focus on activation.
            let focused = automation
                .GetFocusedElement()
                .is_ok_and(|now| same(automation, &now, element));
            if focused {
                return true;
            }
            if attempt < 3 {
                if let Err(e) = element.SetFocus() {
                    debug!("[smart-paste] SetFocus failed: {e}");
                }
                thread::sleep(Duration::from_millis(40));
            }
        }
        info!("[smart-paste] the text box didn't take the focus");
        false
    }

    /// Windows only lets the app in front hand over the foreground, so share
    /// its input state while asking.
    unsafe fn bring_to_front(window: HWND) -> bool {
        if GetForegroundWindow() == window {
            return true;
        }
        if IsIconic(window).as_bool() {
            let _ = ShowWindow(window, SW_RESTORE);
        }
        let ours = GetCurrentThreadId();
        let front = GetWindowThreadProcessId(GetForegroundWindow(), None);
        let attached =
            front != 0 && front != ours && AttachThreadInput(ours, front, true).as_bool();
        let _ = BringWindowToTop(window);
        let _ = SetForegroundWindow(window);
        if attached {
            let _ = AttachThreadInput(ours, front, false);
        }
        for _ in 0..10 {
            if GetForegroundWindow() == window {
                return true;
            }
            thread::sleep(Duration::from_millis(20));
        }
        false
    }

    const MODIFIERS: [(VIRTUAL_KEY, KEYBD_EVENT_FLAGS); 8] = [
        (VK_LCONTROL, KEYBD_EVENT_FLAGS(0)),
        (VK_RCONTROL, KEYEVENTF_EXTENDEDKEY),
        (VK_LSHIFT, KEYBD_EVENT_FLAGS(0)),
        (VK_RSHIFT, KEYBD_EVENT_FLAGS(0)),
        (VK_LMENU, KEYBD_EVENT_FLAGS(0)),
        (VK_RMENU, KEYEVENTF_EXTENDEDKEY),
        (VK_LWIN, KEYEVENTF_EXTENDEDKEY),
        (VK_RWIN, KEYEVENTF_EXTENDEDKEY),
    ];

    fn is_down(key: VIRTUAL_KEY) -> bool {
        // SAFETY: no preconditions.
        unsafe { GetAsyncKeyState(key.0 as i32) < 0 }
    }

    /// Makes sure no modifier key is down. With Alt still held from the
    /// shortcut, Ctrl+V reaches the app as Ctrl+Alt+V and pastes nothing.
    /// Waits for the user to let go, then lets go for them.
    pub fn release_modifiers() {
        let began = Instant::now();
        let held = loop {
            let held: Vec<_> = MODIFIERS.iter().filter(|(key, _)| is_down(*key)).collect();
            if held.is_empty() {
                if began.elapsed() > Duration::from_millis(5) {
                    info!(
                        "[smart-paste] waited {:?} for the shortcut's keys",
                        began.elapsed()
                    );
                }
                return;
            }
            if began.elapsed() >= MODIFIER_GRACE {
                break held;
            }
            thread::sleep(Duration::from_millis(5));
        };

        info!(
            "[smart-paste] releasing {} held modifier key(s)",
            held.len()
        );
        let mut inputs = vec![
            key_event(MENU_MASK, KEYBD_EVENT_FLAGS(0)),
            key_event(MENU_MASK, KEYEVENTF_KEYUP),
        ];
        inputs.extend(
            held.iter()
                .map(|(key, flags)| key_event(*key, *flags | KEYEVENTF_KEYUP)),
        );
        // SAFETY: `inputs` is a valid slice and the size matches its elements.
        let sent = unsafe { SendInput(&inputs, std::mem::size_of::<INPUT>() as i32) };
        if sent as usize != inputs.len() {
            warn!("[smart-paste] Windows refused to release the held keys");
        }
    }

    fn key_event(key: VIRTUAL_KEY, flags: KEYBD_EVENT_FLAGS) -> INPUT {
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: key,
                    dwFlags: flags,
                    ..Default::default()
                },
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use TextInput::{No, Unknown, Yes};

    fn situation(at_start: TextInput, now: TextInput) -> Situation {
        Situation {
            now,
            at_start,
            same_element: false,
            same_window: false,
        }
    }

    #[test]
    fn a_text_box_the_user_moved_to_wins() {
        assert_eq!(plan(situation(Yes, Yes)), Plan::Stay);
        assert_eq!(plan(situation(No, Yes)), Plan::Stay);
    }

    #[test]
    fn goes_back_when_focus_left_the_text_box() {
        assert_eq!(plan(situation(Yes, No)), Plan::GoBack);
        // It may well have been one, as in a terminal or a game's chat.
        assert_eq!(plan(situation(Unknown, No)), Plan::GoBack);
    }

    #[test]
    fn unknown_focus_goes_back_only_within_the_same_window() {
        let elsewhere = situation(Yes, Unknown);
        assert_eq!(plan(elsewhere), Plan::Stay);
        let same_window = Situation {
            same_window: true,
            ..elsewhere
        };
        assert_eq!(plan(same_window), Plan::GoBack);
    }

    #[test]
    fn unchanged_focus_is_left_alone() {
        for input in [Yes, No, Unknown] {
            let s = Situation {
                same_element: true,
                same_window: true,
                ..situation(input, input)
            };
            // A button focused all along still isn't a text box.
            let expected = if input == No {
                Plan::TryPointer
            } else {
                Plan::Stay
            };
            assert_eq!(plan(s), expected, "{input:?}");
        }
    }

    #[test]
    fn looks_under_the_pointer_when_there_is_nothing_to_go_back_to() {
        assert_eq!(plan(situation(No, No)), Plan::TryPointer);
    }

    #[test]
    fn apps_that_do_not_describe_themselves_get_a_plain_paste() {
        assert_eq!(plan(situation(Unknown, Unknown)), Plan::Stay);
        assert_eq!(plan(situation(No, Unknown)), Plan::Stay);
    }
}
