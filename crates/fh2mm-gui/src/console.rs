//! Manages the console window of the GUI process on Windows.
//!
//! The GUI is built as a Windows subsystem executable, so Windows does not
//! create a console for it. When started from a terminal, the process attaches
//! to that terminal's console and never hides it; otherwise a console is
//! allocated on demand when the user asks to see it.

/// Whether this process controls the console it uses.
///
/// `false` means the console belongs to the terminal that opened the app; in
/// that case it is never shown, hidden, or replaced.
#[derive(Debug, Clone, Copy)]
pub struct ConsoleState {
    pub owned: bool,
}

#[cfg(windows)]
pub fn init(show: bool) -> ConsoleState {
    if attached_to_parent() {
        return ConsoleState { owned: false };
    }
    if show {
        ensure_console();
    }
    ConsoleState { owned: true }
}

#[cfg(windows)]
pub fn set_visible(show: bool) {
    if is_shared() {
        return;
    }
    if show {
        ensure_console();
        set_window_visible(true);
    } else {
        set_window_visible(false);
    }
}

#[cfg(windows)]
fn attached_to_parent() -> bool {
    if current_window().is_some() {
        return true;
    }
    let attached = unsafe {
        windows_sys::Win32::System::Console::AttachConsole(
            windows_sys::Win32::System::Console::ATTACH_PARENT_PROCESS,
        )
    };
    attached != 0
}

/// Attaches to a terminal console, or allocates a new console window.
#[cfg(windows)]
fn ensure_console() {
    if current_window().is_some() {
        return;
    }
    unsafe {
        windows_sys::Win32::System::Console::AllocConsole();
    }
}

#[cfg(windows)]
fn set_window_visible(visible: bool) {
    let Some(hwnd) = current_window() else {
        return;
    };
    let command = if visible {
        windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOW
    } else {
        windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE
    };
    unsafe {
        windows_sys::Win32::UI::WindowsAndMessaging::ShowWindow(hwnd, command);
    }
}

/// A console shared with other processes belongs to the terminal the user
/// launched the app from. A console allocated by `AllocConsole` has only us.
#[cfg(windows)]
fn is_shared() -> bool {
    let mut processes = [0u32; 8];
    let count = unsafe {
        windows_sys::Win32::System::Console::GetConsoleProcessList(
            processes.as_mut_ptr(),
            processes.len() as u32,
        )
    };
    count > 1
}

#[cfg(windows)]
fn current_window() -> Option<windows_sys::Win32::Foundation::HWND> {
    let hwnd = unsafe { windows_sys::Win32::System::Console::GetConsoleWindow() };
    (!hwnd.is_null()).then_some(hwnd)
}

#[cfg(not(windows))]
pub fn init(_show: bool) -> ConsoleState {
    ConsoleState { owned: false }
}

#[cfg(not(windows))]
pub fn set_visible(_show: bool) {}
