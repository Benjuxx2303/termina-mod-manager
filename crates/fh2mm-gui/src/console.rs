//! Shows or hides the console window that the executable owns.
//!
//! A console shared with the terminal the user launched us from is never
//! touched: hiding somebody else's window would be surprising.

/// Whether the console window belongs to this process only.
#[derive(Debug, Clone, Copy)]
pub struct ConsoleState {
    pub owned: bool,
}

#[cfg(windows)]
pub fn init(show: bool) -> ConsoleState {
    let owned = owns_console();
    if owned {
        set_visible(show);
    }
    ConsoleState { owned }
}

#[cfg(windows)]
pub fn set_visible(show: bool) {
    if !owns_console() {
        return;
    }
    let hwnd = unsafe { windows_sys::Win32::System::Console::GetConsoleWindow() };
    if hwnd.is_null() {
        return;
    }
    let command = if show {
        windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOW
    } else {
        windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE
    };
    unsafe {
        windows_sys::Win32::UI::WindowsAndMessaging::ShowWindow(hwnd, command);
    }
}

/// A console attached to a single process was created for us. When the user
/// started the app from a terminal, more processes share it.
#[cfg(windows)]
fn owns_console() -> bool {
    let mut processes = [0u32; 8];
    let count = unsafe {
        windows_sys::Win32::System::Console::GetConsoleProcessList(
            processes.as_mut_ptr(),
            processes.len() as u32,
        )
    };
    count == 1
}

#[cfg(not(windows))]
pub fn init(_show: bool) -> ConsoleState {
    ConsoleState { owned: false }
}

#[cfg(not(windows))]
pub fn set_visible(_show: bool) {}
