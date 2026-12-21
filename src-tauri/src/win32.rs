//! Win32 integration for strict click-through overlays, idle detection, and fullscreen state.

#[cfg(windows)]
mod imp {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::System::SystemInformation::GetTickCount;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    use windows_sys::Win32::UI::Shell::{
        SHQueryUserNotificationState, QUNS_BUSY, QUNS_PRESENTATION_MODE,
        QUNS_RUNNING_D3D_FULL_SCREEN,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetWindowLongPtrW, SetWindowLongPtrW, SetWindowPos, GWL_EXSTYLE, HWND_TOPMOST,
        SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, WS_EX_LAYERED,
        WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
    };

    /// Enforces click-through, always-on-top, non-activating, Alt+Tab-hidden extended window styles.
    pub fn apply_overlay_styles(raw_hwnd: isize) {
        let hwnd = raw_hwnd as HWND;
        if hwnd.is_null() {
            return;
        }
        unsafe {
            let current = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            let required = (WS_EX_LAYERED
                | WS_EX_TRANSPARENT
                | WS_EX_TOPMOST
                | WS_EX_TOOLWINDOW
                | WS_EX_NOACTIVATE) as isize;
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, current | required);
            SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
        }
    }

    /// Gently re-asserts topmost Z-order without stealing focus or activating the window.
    pub fn keep_overlay_topmost(raw_hwnd: isize) {
        let hwnd = raw_hwnd as HWND;
        if hwnd.is_null() {
            return;
        }
        unsafe {
            SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    }

    /// Returns milliseconds elapsed since the last mouse or keyboard input across Windows.
    pub fn idle_duration_ms() -> u64 {
        let mut lii = LASTINPUTINFO {
            cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
            dwTime: 0,
        };
        unsafe {
            if GetLastInputInfo(&mut lii) == 0 {
                return 0;
            }
            // Wrapping subtraction safely handles the 49.7-day 32-bit tick rollover.
            let elapsed = GetTickCount().wrapping_sub(lii.dwTime);
            elapsed as u64
        }
    }

    /// Returns true when Windows reports a busy, fullscreen Direct3D, or presentation state.
    pub fn is_fullscreen_busy() -> bool {
        let mut state: i32 = 0;
        unsafe {
            if SHQueryUserNotificationState(&mut state) != 0 {
                return false;
            }
        }
        state == QUNS_BUSY
            || state == QUNS_RUNNING_D3D_FULL_SCREEN
            || state == QUNS_PRESENTATION_MODE
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn apply_overlay_styles(_raw_hwnd: isize) {}
    pub fn keep_overlay_topmost(_raw_hwnd: isize) {}
    pub fn idle_duration_ms() -> u64 {
        0
    }
    pub fn is_fullscreen_busy() -> bool {
        false
    }
}

pub use imp::{apply_overlay_styles, idle_duration_ms, is_fullscreen_busy, keep_overlay_topmost};
