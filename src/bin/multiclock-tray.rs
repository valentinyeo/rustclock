#![cfg_attr(windows, windows_subsystem = "windows")]

use std::env;
use std::process::ExitCode;

use multiclock_rs::core::config::Config;
use multiclock_rs::core::model::{earned_amount, format_tray_elapsed, PollMode};

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn run_self_test() -> Result<String, String> {
    if PollMode::resolve(false, true, true, false) != PollMode::Suspended {
        return Err("display-off suspend check failed".to_string());
    }
    if PollMode::resolve(true, true, false, true).interval_and_tolerance_ms()
        != Some((300_000, 5_000))
    {
        return Err("battery idle poll interval failed".to_string());
    }
    if format_tray_elapsed(3665) != "1h 01m" || format_tray_elapsed(65) != "1m 05s" {
        return Err("tray elapsed formatting failed".to_string());
    }
    let earned = earned_amount(120.0, 1800);
    if (earned - 60.0).abs() > 0.001 {
        return Err("earned amount math failed".to_string());
    }
    Ok(format!(
        "self-test ok version={VERSION} earned_check={earned:.2}"
    ))
}

fn handle_cli_flags(args: &[String]) -> Option<ExitCode> {
    let first = args.first().map(String::as_str)?;
    match first {
        "--version" | "-V" => {
            println!("multiclock-tray {VERSION}");
            Some(ExitCode::SUCCESS)
        }
        "--help" | "-h" => {
            println!(
                "multiclock-tray {VERSION}\n\n\
                 Power-aware Windows system tray companion for Multi-Clock.\n\n\
                 Flags:\n  --version\n  --help\n  --doctor\n  --self-test"
            );
            Some(ExitCode::SUCCESS)
        }
        "--doctor" => {
            let platform = if cfg!(windows) {
                "windows"
            } else {
                "non-windows"
            };
            let configured = Config::load_from_env_and_disk().is_ok();
            println!("ok version={VERSION} platform={platform} configured={configured}");
            Some(ExitCode::SUCCESS)
        }
        "--self-test" => match run_self_test() {
            Ok(msg) => {
                println!("{msg}");
                Some(ExitCode::SUCCESS)
            }
            Err(err) => {
                eprintln!("multiclock-tray self-test failed: {err}");
                Some(ExitCode::from(1))
            }
        },
        _ => None,
    }
}

#[cfg(not(windows))]
fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if let Some(code) = handle_cli_flags(&args) {
        return code;
    }
    eprintln!(
        "multiclock-tray GUI runs on Windows. Use `multiclock` CLI on Linux, or pass --self-test."
    );
    ExitCode::from(1)
}

#[cfg(windows)]
fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if let Some(code) = handle_cli_flags(&args) {
        return code;
    }
    win_tray::run();
    ExitCode::SUCCESS
}

#[cfg(windows)]
mod win_tray {
    use std::cell::RefCell;
    use std::ffi::c_void;
    use std::ptr::{null, null_mut};

    use multiclock_rs::core::client::ApiClient;
    use multiclock_rs::core::config::Config;
    use multiclock_rs::core::model::{
        earned_amount, format_tray_elapsed, ClientInfo, PollMode, Timer,
    };

    use windows_sys::core::GUID;
    use windows_sys::Win32::Foundation::{
        HINSTANCE, HWND, LPARAM, LRESULT, MAX_PATH, POINT, RECT, WPARAM,
    };
    use windows_sys::Win32::Graphics::Gdi::{
        CreateBitmap, CreateCompatibleDC, CreateDIBSection, CreateFontW, CreateSolidBrush,
        DeleteDC, DeleteObject, DrawTextW, FillRect, GetDC, ReleaseDC, SelectObject, SetBkMode,
        SetTextColor, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, DT_END_ELLIPSIS,
        DT_LEFT, DT_NOPREFIX, DT_RIGHT, DT_SINGLELINE, HBRUSH, HFONT, TRANSPARENT,
    };
    use windows_sys::Win32::System::LibraryLoader::{GetModuleFileNameW, GetModuleHandleW};
    use windows_sys::Win32::System::Power::{
        GetSystemPowerStatus, RegisterPowerSettingNotification, UnregisterPowerSettingNotification,
        HPOWERNOTIFY, POWERBROADCAST_SETTING, SYSTEM_POWER_STATUS,
    };
    use windows_sys::Win32::System::Threading::{
        CreateProcessW, GetCurrentProcess, ProcessPowerThrottling, SetProcessInformation,
        PROCESS_INFORMATION, PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        PROCESS_POWER_THROTTLING_EXECUTION_SPEED, PROCESS_POWER_THROTTLING_STATE, STARTUPINFOW,
    };
    use windows_sys::Win32::UI::Controls::{DRAWITEMSTRUCT, MEASUREITEMSTRUCT, ODS_SELECTED};
    use windows_sys::Win32::UI::Shell::{
        ShellExecuteW, Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_INFO,
        NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreateIcon, CreateIconIndirect, CreatePopupMenu, CreateWindowExW,
        DefWindowProcW, DestroyIcon, DestroyMenu, DestroyWindow, DispatchMessageW, GetCursorPos,
        GetMessageW, GetSystemMetrics, KillTimer, LoadCursorW, LoadIconW, PostQuitMessage,
        RegisterClassExW, SendMessageW, SetCoalescableTimer, SetForegroundWindow,
        SetWindowLongPtrW, SetWindowPos, ShowWindow, TrackPopupMenu, TranslateMessage,
        BS_DEFPUSHBUTTON, BS_FLAT, BS_PUSHBUTTON, CBS_AUTOHSCROLL, CBS_DROPDOWN, CBS_HASSTRINGS,
        CBS_SORT, CB_ADDSTRING, CB_FINDSTRINGEXACT, CB_GETCURSEL, CB_RESETCONTENT, CB_SETCURSEL,
        ES_AUTOHSCROLL, GWLP_ID, HICON, ICONINFO, IDC_ARROW, IDI_APPLICATION, LBS_HASSTRINGS,
        LBS_NOINTEGRALHEIGHT, LBS_NOTIFY, LBS_OWNERDRAWFIXED, LB_ADDSTRING, LB_GETCURSEL,
        LB_RESETCONTENT, MF_GRAYED, MF_SEPARATOR, MF_STRING, MSG, PBT_APMRESUMEAUTOMATIC,
        PBT_APMRESUMESUSPEND, PBT_APMSUSPEND, PBT_POWERSETTINGCHANGE, SM_CXSCREEN, SM_CYSCREEN,
        SWP_NOACTIVATE, SWP_NOSIZE, SW_HIDE, SW_SHOW, TPM_RIGHTBUTTON, WM_ACTIVATE, WM_APP,
        WM_COMMAND, WM_DESTROY, WM_DRAWITEM, WM_GETTEXT, WM_GETTEXTLENGTH, WM_LBUTTONUP,
        WM_MEASUREITEM, WM_POWERBROADCAST, WM_RBUTTONUP, WM_SETFONT, WM_SETTEXT, WM_TIMER,
        WNDCLASSEXW, WS_BORDER, WS_CAPTION, WS_CHILD, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
        WS_SYSMENU, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
    };

    const COLOR_BTNFACE: u32 = 15;
    const SS_LEFT: u32 = 0;

    const WM_TRAYICON: u32 = WM_APP + 1;
    const TIMER_REFRESH: usize = 1;
    const POPUP_W: i32 = 380;
    const POPUP_H: i32 = 465;
    const TAB_H: i32 = 32;
    const MARGIN: i32 = 10;
    const CTRL_H: i32 = 26;
    const BTN_H: i32 = 32;
    const CARD_H: u32 = 76;

    const IDC_TAB_RUNNING: i32 = 100;
    const IDC_TAB_NEW: i32 = 101;
    const IDC_TIMER_LIST: i32 = 102;
    const IDC_STOP_BTN: i32 = 103;
    const IDC_CLIENT_COMBO: i32 = 104;
    const IDC_DESC_EDIT: i32 = 105;
    const IDC_START_BTN: i32 = 106;
    const IDC_STATUS_LABEL: i32 = 107;
    const IDC_REFRESH_BTN: i32 = 108;
    const IDC_DASHBOARD_BTN: i32 = 109;
    const IDC_PAUSE_BTN: i32 = 110;
    const IDC_EDIT_DESC: i32 = 111;
    const IDC_EDIT_NOTES: i32 = 112;
    const IDC_EDIT_RATE: i32 = 113;
    const IDC_EDIT_SAVE: i32 = 114;
    const IDC_EDIT_CANCEL: i32 = 115;

    const MENU_EXIT: usize = 1;
    const MENU_DASHBOARD: usize = 2;
    const MENU_RESTART: usize = 3;

    const GUID_CONSOLE_DISPLAY_STATE: GUID = GUID {
        data1: 0x6FE6_9556,
        data2: 0x704A,
        data3: 0x47A0,
        data4: [0x8F, 0x24, 0xC2, 0x8D, 0x93, 0x6F, 0xDA, 0x47],
    };
    const GUID_ACDC_POWER_SOURCE: GUID = GUID {
        data1: 0x5D3E_9A59,
        data2: 0xE9D5,
        data3: 0x4B00,
        data4: [0xA6, 0xBD, 0xFF, 0x34, 0xFF, 0x51, 0x65, 0x48],
    };

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Tab {
        Running,
        NewTimer,
    }

    struct TrayState {
        main_hwnd: HWND,
        popup_hwnd: HWND,
        popup_visible: bool,
        active_tab: Tab,
        font: HFONT,
        font_bold: HFONT,
        font_small: HFONT,
        #[allow(dead_code)]
        btn_running: HWND,
        #[allow(dead_code)]
        btn_new: HWND,
        timer_list: HWND,
        btn_stop: HWND,
        btn_pause: HWND,
        btn_refresh: HWND,
        combo_client: HWND,
        edit_desc: HWND,
        btn_start: HWND,
        lbl_client: HWND,
        lbl_desc: HWND,
        lbl_status: HWND,
        btn_dashboard: HWND,
        lbl_edit_desc: HWND,
        edit_timer_desc: HWND,
        lbl_edit_notes: HWND,
        edit_timer_notes: HWND,
        lbl_edit_rate: HWND,
        edit_timer_rate: HWND,
        btn_edit_save: HWND,
        btn_edit_cancel: HWND,
        editing_timer_id: Option<String>,
        client: Option<ApiClient>,
        timers: Vec<Timer>,
        clients: Vec<ClientInfo>,
        prev_timer_count: usize,
        clock_icon: HICON,
        count_icons: [HICON; 10],
        last_tray_count: Option<usize>,
        nid: NOTIFYICONDATAW,
        display_on: bool,
        system_awake: bool,
        on_battery: bool,
        timer_armed: bool,
    }

    thread_local! {
        static TRAY: RefCell<Option<TrayState>> = const { RefCell::new(None) };
    }

    fn with_tray<F, R>(f: F) -> Option<R>
    where
        F: FnOnce(&mut TrayState) -> R,
    {
        TRAY.with(|c| {
            let mut b = c.try_borrow_mut().ok()?;
            Some(f(b.as_mut()?))
        })
    }

    unsafe fn show_popup_outer() {
        let Some(popup_hwnd) = with_tray(|st| st.popup_hwnd) else {
            return;
        };
        let mut pt = POINT { x: 0, y: 0 };
        GetCursorPos(&mut pt);
        let sw = GetSystemMetrics(SM_CXSCREEN);
        let sh = GetSystemMetrics(SM_CYSCREEN);
        let x = (pt.x - POPUP_W / 2).clamp(0, (sw - POPUP_W).max(0));
        let y = (pt.y - POPUP_H).clamp(0, (sh - POPUP_H).max(0));
        SetWindowPos(
            popup_hwnd,
            null_mut(),
            x,
            y,
            0,
            0,
            SWP_NOSIZE | SWP_NOACTIVATE,
        );
        ShowWindow(popup_hwnd, SW_SHOW);
        SetForegroundWindow(popup_hwnd);
        with_tray(|st| {
            st.popup_visible = true;
            st.sync_poll_timer();
            st.refresh_data();
        });
    }

    unsafe fn hide_popup_outer() {
        let popup_hwnd = with_tray(|st| {
            if st.popup_visible {
                st.popup_visible = false;
                st.sync_poll_timer();
                Some(st.popup_hwnd)
            } else {
                None
            }
        })
        .flatten();
        if let Some(hwnd) = popup_hwnd {
            ShowWindow(hwnd, SW_HIDE);
        }
    }

    fn to_wide(s: &str) -> Vec<u16> {
        let mut out: Vec<u16> = s.encode_utf16().collect();
        out.push(0);
        out
    }

    fn guid_eq(a: &GUID, b: &GUID) -> bool {
        a.data1 == b.data1 && a.data2 == b.data2 && a.data3 == b.data3 && a.data4 == b.data4
    }

    fn read_window_text(hwnd: HWND) -> String {
        unsafe {
            let len = SendMessageW(hwnd, WM_GETTEXTLENGTH, 0, 0);
            if len <= 0 {
                return String::new();
            }
            let mut buf = vec![0u16; len as usize + 1];
            let got = SendMessageW(hwnd, WM_GETTEXT, buf.len(), buf.as_mut_ptr() as isize);
            if got <= 0 {
                return String::new();
            }
            String::from_utf16_lossy(&buf[..got as usize])
        }
    }

    fn set_window_text(hwnd: HWND, text: &str) {
        if hwnd.is_null() {
            return;
        }
        let w = to_wide(text);
        unsafe {
            SendMessageW(hwnd, WM_SETTEXT, 0, w.as_ptr() as isize);
        }
    }

    fn is_on_battery() -> bool {
        unsafe {
            let mut sps: SYSTEM_POWER_STATUS = std::mem::zeroed();
            if GetSystemPowerStatus(&mut sps) == 0 {
                return false;
            }
            sps.ACLineStatus == 0
        }
    }

    fn enable_eco_qos() {
        unsafe {
            let mut st = PROCESS_POWER_THROTTLING_STATE {
                Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
                ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
                StateMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
            };
            SetProcessInformation(
                GetCurrentProcess(),
                ProcessPowerThrottling,
                (&mut st as *mut PROCESS_POWER_THROTTLING_STATE).cast(),
                std::mem::size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
            );
        }
    }

    unsafe fn create_clock_icon(hinst: HINSTANCE) -> HICON {
        const P: [[u8; 16]; 16] = [
            [0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0],
            [0, 0, 0, 1, 1, 0, 0, 0, 0, 0, 0, 1, 1, 0, 0, 0],
            [0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0],
            [0, 1, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 1, 0],
            [0, 1, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 1, 0],
            [1, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 1],
            [1, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 1],
            [1, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 0, 0, 0, 0, 1],
            [1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1],
            [1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1],
            [1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1],
            [0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0],
            [0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0],
            [0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0],
            [0, 0, 0, 1, 1, 0, 0, 0, 0, 0, 0, 1, 1, 0, 0, 0],
            [0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0],
        ];
        let mut xor_bits = [0u8; 16 * 16 * 4];
        let mut and_bits = [0u8; 16 * 4];
        for (row, prow) in P.iter().enumerate() {
            let mut b0 = 0u8;
            let mut b1 = 0u8;
            for (col, &px) in prow.iter().enumerate() {
                let idx = (row * 16 + col) * 4;
                if px == 1 {
                    xor_bits[idx..idx + 4].copy_from_slice(&[0xFF, 0xFF, 0xFF, 0xFF]);
                } else if col < 8 {
                    b0 |= 1 << (7 - col);
                } else {
                    b1 |= 1 << (15 - col);
                }
            }
            and_bits[row * 4] = b0;
            and_bits[row * 4 + 1] = b1;
        }
        CreateIcon(hinst, 16, 16, 1, 32, and_bits.as_ptr(), xor_bits.as_ptr())
    }

    unsafe fn create_count_icon(count: usize) -> HICON {
        const DIGITS: [[[u8; 5]; 7]; 10] = [
            [
                [0, 1, 1, 1, 0],
                [1, 0, 0, 0, 1],
                [1, 0, 0, 1, 1],
                [1, 0, 1, 0, 1],
                [1, 1, 0, 0, 1],
                [1, 0, 0, 0, 1],
                [0, 1, 1, 1, 0],
            ],
            [
                [0, 0, 1, 0, 0],
                [0, 1, 1, 0, 0],
                [0, 0, 1, 0, 0],
                [0, 0, 1, 0, 0],
                [0, 0, 1, 0, 0],
                [0, 0, 1, 0, 0],
                [0, 1, 1, 1, 0],
            ],
            [
                [0, 1, 1, 1, 0],
                [1, 0, 0, 0, 1],
                [0, 0, 0, 0, 1],
                [0, 0, 0, 1, 0],
                [0, 0, 1, 0, 0],
                [0, 1, 0, 0, 0],
                [1, 1, 1, 1, 1],
            ],
            [
                [0, 1, 1, 1, 0],
                [1, 0, 0, 0, 1],
                [0, 0, 0, 0, 1],
                [0, 0, 1, 1, 0],
                [0, 0, 0, 0, 1],
                [1, 0, 0, 0, 1],
                [0, 1, 1, 1, 0],
            ],
            [
                [0, 0, 0, 1, 0],
                [0, 0, 1, 1, 0],
                [0, 1, 0, 1, 0],
                [1, 0, 0, 1, 0],
                [1, 1, 1, 1, 1],
                [0, 0, 0, 1, 0],
                [0, 0, 0, 1, 0],
            ],
            [
                [1, 1, 1, 1, 1],
                [1, 0, 0, 0, 0],
                [1, 1, 1, 1, 0],
                [0, 0, 0, 0, 1],
                [0, 0, 0, 0, 1],
                [1, 0, 0, 0, 1],
                [0, 1, 1, 1, 0],
            ],
            [
                [0, 1, 1, 1, 0],
                [1, 0, 0, 0, 0],
                [1, 0, 0, 0, 0],
                [1, 1, 1, 1, 0],
                [1, 0, 0, 0, 1],
                [1, 0, 0, 0, 1],
                [0, 1, 1, 1, 0],
            ],
            [
                [1, 1, 1, 1, 1],
                [0, 0, 0, 0, 1],
                [0, 0, 0, 1, 0],
                [0, 0, 1, 0, 0],
                [0, 0, 1, 0, 0],
                [0, 0, 1, 0, 0],
                [0, 0, 1, 0, 0],
            ],
            [
                [0, 1, 1, 1, 0],
                [1, 0, 0, 0, 1],
                [1, 0, 0, 0, 1],
                [0, 1, 1, 1, 0],
                [1, 0, 0, 0, 1],
                [1, 0, 0, 0, 1],
                [0, 1, 1, 1, 0],
            ],
            [
                [0, 1, 1, 1, 0],
                [1, 0, 0, 0, 1],
                [1, 0, 0, 0, 1],
                [0, 1, 1, 1, 1],
                [0, 0, 0, 0, 1],
                [1, 0, 0, 0, 1],
                [0, 1, 1, 1, 0],
            ],
        ];
        let screen_dc = GetDC(null_mut());
        if screen_dc.is_null() {
            return null_mut();
        }
        let mem_dc = CreateCompatibleDC(screen_dc);
        if mem_dc.is_null() {
            ReleaseDC(null_mut(), screen_dc);
            return null_mut();
        }
        let mut bmi: BITMAPINFO = std::mem::zeroed();
        bmi.bmiHeader = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: 16,
            biHeight: -16,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            biSizeImage: 0,
            biXPelsPerMeter: 0,
            biYPelsPerMeter: 0,
            biClrUsed: 0,
            biClrImportant: 0,
        };
        let mut bits_ptr: *mut c_void = null_mut();
        let color_bmp =
            CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, &mut bits_ptr, null_mut(), 0);
        if color_bmp.is_null() || bits_ptr.is_null() {
            DeleteDC(mem_dc);
            ReleaseDC(null_mut(), screen_dc);
            return null_mut();
        }
        let bits = std::slice::from_raw_parts_mut(bits_ptr as *mut u8, 16 * 16 * 4);
        for row in 0..16i32 {
            for col in 0..16i32 {
                let idx = ((row * 16 + col) * 4) as usize;
                let dx = col - 8;
                let dy = row - 8;
                let d2 = dx * dx + dy * dy;
                if d2 <= 56 {
                    bits[idx..idx + 4].copy_from_slice(&[0x5E, 0xC5, 0x22, 0xFF]);
                } else if d2 <= 64 {
                    bits[idx..idx + 4].copy_from_slice(&[0x2F, 0x63, 0x11, 0x80]);
                } else {
                    bits[idx..idx + 4].copy_from_slice(&[0, 0, 0, 0]);
                }
            }
        }
        let glyph = &DIGITS[count.min(9)];
        for (gr, row) in glyph.iter().enumerate() {
            for (gc, &px) in row.iter().enumerate() {
                if px == 1 {
                    let idx = ((5 + gr) * 16 + (6 + gc)) * 4;
                    bits[idx..idx + 4].copy_from_slice(&[0xFF, 0xFF, 0xFF, 0xFF]);
                }
            }
        }
        let mask_bits = [0u8; 16 * 4];
        let mask_bmp = CreateBitmap(16, 16, 1, 1, mask_bits.as_ptr().cast());
        let icon = if mask_bmp.is_null() {
            null_mut()
        } else {
            let ii = ICONINFO {
                fIcon: 1,
                xHotspot: 0,
                yHotspot: 0,
                hbmMask: mask_bmp,
                hbmColor: color_bmp,
            };
            let h = CreateIconIndirect(&ii);
            DeleteObject(mask_bmp);
            h
        };
        DeleteObject(color_bmp);
        DeleteDC(mem_dc);
        ReleaseDC(null_mut(), screen_dc);
        icon
    }

    impl TrayState {
        fn sync_poll_timer(&mut self) {
            let mode = PollMode::resolve(
                self.display_on,
                self.system_awake,
                self.popup_visible,
                self.on_battery,
            );
            unsafe {
                if let Some((interval, tol)) = mode.interval_and_tolerance_ms() {
                    SetCoalescableTimer(self.main_hwnd, TIMER_REFRESH, interval, None, tol);
                    self.timer_armed = true;
                } else if self.timer_armed {
                    KillTimer(self.main_hwnd, TIMER_REFRESH);
                    self.timer_armed = false;
                }
            }
        }

        fn show_balloon(&mut self, title: &str, msg: &str) {
            let wt = to_wide(title);
            let wm = to_wide(msg);
            self.nid.szInfoTitle.fill(0);
            let tl = wt.len().min(self.nid.szInfoTitle.len() - 1);
            self.nid.szInfoTitle[..tl].copy_from_slice(&wt[..tl]);
            self.nid.szInfo.fill(0);
            let ml = wm.len().min(self.nid.szInfo.len() - 1);
            self.nid.szInfo[..ml].copy_from_slice(&wm[..ml]);
            self.nid.dwInfoFlags = NIIF_INFO;
            self.nid.uFlags |= NIF_INFO;
            unsafe {
                Shell_NotifyIconW(NIM_MODIFY, &self.nid);
            }
            self.nid.uFlags &= !NIF_INFO;
        }

        fn update_tray_badge(&mut self) {
            let count = self.timers.len();
            if self.last_tray_count == Some(count) {
                return;
            }
            self.last_tray_count = Some(count);
            let tip = format!(
                "MultiClock - {count} timer{}",
                if count == 1 { "" } else { "s" }
            );
            let wt = to_wide(&tip);
            self.nid.szTip.fill(0);
            let n = wt.len().min(self.nid.szTip.len() - 1);
            self.nid.szTip[..n].copy_from_slice(&wt[..n]);
            if count == 0 {
                self.nid.hIcon = if !self.clock_icon.is_null() {
                    self.clock_icon
                } else {
                    unsafe { LoadIconW(null_mut(), IDI_APPLICATION) }
                };
            } else {
                let d = count.min(9);
                if self.count_icons[d].is_null() {
                    self.count_icons[d] = unsafe { create_count_icon(count) };
                }
                if !self.count_icons[d].is_null() {
                    self.nid.hIcon = self.count_icons[d];
                }
            }
            unsafe {
                Shell_NotifyIconW(NIM_MODIFY, &self.nid);
            }
        }

        fn refresh_data(&mut self) {
            let Some(client) = &self.client else {
                set_window_text(self.lbl_status, "No config found.");
                return;
            };
            let old_count = self.timers.len();
            if let Ok(timers) = client.list_timers() {
                self.timers = timers;
            }
            if self.popup_visible {
                if let Ok(clients) = client.list_clients() {
                    self.clients = clients;
                }
            }
            let new_count = self.timers.len();
            if new_count > old_count && self.prev_timer_count > 0 {
                if let Some(newest) = self.timers.last() {
                    let msg = format!("{} - {}", newest.client_name, newest.task_description);
                    self.show_balloon("Timer Started", &msg);
                }
            }
            self.prev_timer_count = new_count;
            if self.popup_visible {
                self.update_timer_list();
                self.update_client_combo();
            }
            self.update_tray_badge();
        }

        fn update_timer_list(&self) {
            unsafe {
                SendMessageW(self.timer_list, LB_RESETCONTENT, 0, 0);
                for t in &self.timers {
                    let w = to_wide(&format!("{} - {}", t.client_name, t.task_description));
                    SendMessageW(self.timer_list, LB_ADDSTRING, 0, w.as_ptr() as isize);
                }
            }
            if self.timers.is_empty() {
                set_window_text(self.lbl_status, "No active timers.");
                return;
            }
            let total: f64 = self
                .timers
                .iter()
                .map(|t| earned_amount(t.hourly_rate.unwrap_or(0.0), t.elapsed_seconds))
                .sum();
            let count = self.timers.len();
            let s = if total > 0.0 {
                format!(
                    "{count} timer{} running  |  ${total:.2} earned",
                    if count == 1 { "" } else { "s" }
                )
            } else {
                format!("{count} timer{} running", if count == 1 { "" } else { "s" })
            };
            set_window_text(self.lbl_status, &s);
            set_window_text(self.btn_stop, "Stop Selected");
        }

        fn update_client_combo(&self) {
            let prev = read_window_text(self.combo_client);
            unsafe {
                SendMessageW(self.combo_client, CB_RESETCONTENT, 0, 0);
                for c in &self.clients {
                    let w = to_wide(&c.name);
                    SendMessageW(self.combo_client, CB_ADDSTRING, 0, w.as_ptr() as isize);
                }
                if !prev.is_empty() {
                    let wp = to_wide(&prev);
                    let idx = SendMessageW(
                        self.combo_client,
                        CB_FINDSTRINGEXACT,
                        usize::MAX,
                        wp.as_ptr() as isize,
                    );
                    if idx >= 0 {
                        SendMessageW(self.combo_client, CB_SETCURSEL, idx as usize, 0);
                    }
                }
            }
        }

        fn open_dashboard(&self) {
            let Some(client) = &self.client else {
                set_window_text(self.lbl_status, "Set MULTICLOCK_URL first.");
                return;
            };
            let url = to_wide(&format!("{}/timers", client.config().base_url));
            let verb = to_wide("open");
            unsafe {
                ShellExecuteW(
                    self.main_hwnd,
                    verb.as_ptr(),
                    url.as_ptr(),
                    null(),
                    null(),
                    SW_SHOW,
                );
            }
        }

        fn hide_edit_panel(&mut self) {
            self.editing_timer_id = None;
            unsafe {
                for h in [
                    self.lbl_edit_desc,
                    self.edit_timer_desc,
                    self.lbl_edit_notes,
                    self.edit_timer_notes,
                    self.lbl_edit_rate,
                    self.edit_timer_rate,
                    self.btn_edit_save,
                    self.btn_edit_cancel,
                ] {
                    ShowWindow(h, SW_HIDE);
                }
                for h in [
                    self.timer_list,
                    self.btn_stop,
                    self.btn_pause,
                    self.btn_refresh,
                    self.lbl_status,
                    self.btn_dashboard,
                ] {
                    ShowWindow(h, SW_SHOW);
                }
            }
        }

        fn show_edit_panel(&mut self, idx: usize) {
            let Some(t) = self.timers.get(idx).cloned() else {
                return;
            };
            self.editing_timer_id = Some(t.timer_id);
            set_window_text(self.edit_timer_desc, &t.task_description);
            set_window_text(self.edit_timer_notes, t.notes.as_deref().unwrap_or(""));
            set_window_text(
                self.edit_timer_rate,
                &format!("{:.2}", t.hourly_rate.unwrap_or(0.0)),
            );
            unsafe {
                for h in [
                    self.timer_list,
                    self.btn_stop,
                    self.btn_pause,
                    self.btn_refresh,
                    self.lbl_status,
                    self.btn_dashboard,
                ] {
                    ShowWindow(h, SW_HIDE);
                }
                for h in [
                    self.lbl_edit_desc,
                    self.edit_timer_desc,
                    self.lbl_edit_notes,
                    self.edit_timer_notes,
                    self.lbl_edit_rate,
                    self.edit_timer_rate,
                    self.btn_edit_save,
                    self.btn_edit_cancel,
                ] {
                    ShowWindow(h, SW_SHOW);
                }
            }
        }

        fn switch_tab(&mut self, tab: Tab) {
            self.active_tab = tab;
            self.hide_edit_panel();
            let run_vis = if tab == Tab::Running {
                SW_SHOW
            } else {
                SW_HIDE
            };
            let new_vis = if tab == Tab::NewTimer {
                SW_SHOW
            } else {
                SW_HIDE
            };
            unsafe {
                for h in [
                    self.timer_list,
                    self.btn_stop,
                    self.btn_pause,
                    self.btn_refresh,
                ] {
                    ShowWindow(h, run_vis);
                }
                for h in [
                    self.lbl_client,
                    self.combo_client,
                    self.lbl_desc,
                    self.edit_desc,
                    self.btn_start,
                ] {
                    ShowWindow(h, new_vis);
                }
            }
        }
    }

    unsafe fn draw_timer_card(st: &TrayState, dis: &DRAWITEMSTRUCT) {
        let Some(t) = st.timers.get(dis.itemID as usize) else {
            return;
        };
        let hdc = dis.hDC;
        let selected = (dis.itemState & ODS_SELECTED) != 0;
        let bg_list = CreateSolidBrush(0x00F0_F0F0);
        FillRect(hdc, &dis.rcItem, bg_list);
        DeleteObject(bg_list);

        let card = RECT {
            left: dis.rcItem.left + 4,
            top: dis.rcItem.top + 3,
            right: dis.rcItem.right - 4,
            bottom: dis.rcItem.bottom - 3,
        };
        let bg_card = CreateSolidBrush(if selected { 0x00D4_7800 } else { 0x00FF_FFFF });
        FillRect(hdc, &card, bg_card);
        DeleteObject(bg_card);

        SetBkMode(hdc, TRANSPARENT as i32);
        let old_font = SelectObject(hdc, st.font_bold);
        SetTextColor(hdc, if selected { 0x00FF_FFFF } else { 0x0000_0000 });
        let mut name_rc = RECT {
            left: card.left + 8,
            top: card.top + 6,
            right: card.right - 90,
            bottom: card.top + 24,
        };
        let wn = to_wide(&t.client_name);
        DrawTextW(
            hdc,
            wn.as_ptr(),
            (wn.len() - 1) as i32,
            &mut name_rc,
            DT_LEFT | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
        );

        SetTextColor(hdc, if selected { 0x00FF_FFFF } else { 0x0000_8800 });
        let mut time_rc = RECT {
            left: card.left,
            top: card.top + 6,
            right: card.right - 8,
            bottom: card.top + 24,
        };
        let wt = to_wide(&format_tray_elapsed(t.elapsed_seconds));
        DrawTextW(
            hdc,
            wt.as_ptr(),
            (wt.len() - 1) as i32,
            &mut time_rc,
            DT_RIGHT | DT_SINGLELINE | DT_NOPREFIX,
        );

        SelectObject(hdc, st.font);
        SetTextColor(hdc, if selected { 0x00E0_E0E0 } else { 0x0040_4040 });
        let mut desc_rc = RECT {
            left: card.left + 8,
            top: card.top + 26,
            right: card.right - 8,
            bottom: card.top + 44,
        };
        let wd = to_wide(&t.task_description);
        DrawTextW(
            hdc,
            wd.as_ptr(),
            (wd.len() - 1) as i32,
            &mut desc_rc,
            DT_LEFT | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
        );

        SelectObject(hdc, st.font_small);
        SetTextColor(hdc, if selected { 0x00C0_C0C0 } else { 0x0090_9090 });
        let time_part = t.started_at.get(11..16).unwrap_or(&t.started_at);
        let rate = t.hourly_rate.unwrap_or(0.0);
        let meta = if rate > 0.0 {
            let earned = earned_amount(rate, t.elapsed_seconds);
            format!("Started {time_part}  |  ${rate:.2}/hr  |  ${earned:.2} earned")
        } else {
            format!("Started {time_part}")
        };
        let mut meta_rc = RECT {
            left: card.left + 8,
            top: card.top + 46,
            right: card.right - 8,
            bottom: card.top + 62,
        };
        let wm = to_wide(&meta);
        DrawTextW(
            hdc,
            wm.as_ptr(),
            (wm.len() - 1) as i32,
            &mut meta_rc,
            DT_LEFT | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
        );
        SelectObject(hdc, old_font);
    }

    unsafe fn restart_app(main_hwnd: HWND) {
        let mut buf = [0u16; MAX_PATH as usize];
        let len = GetModuleFileNameW(null_mut(), buf.as_mut_ptr(), buf.len() as u32);
        if len == 0 {
            return;
        }
        let mut si: STARTUPINFOW = std::mem::zeroed();
        si.cb = std::mem::size_of::<STARTUPINFOW>() as u32;
        let mut pi: PROCESS_INFORMATION = std::mem::zeroed();
        CreateProcessW(
            buf.as_ptr(),
            null_mut(),
            null(),
            null(),
            0,
            0,
            null(),
            null(),
            &si,
            &mut pi,
        );
        DestroyWindow(main_hwnd);
    }

    unsafe extern "system" fn main_wnd_proc(
        hwnd: HWND,
        msg: u32,
        wp: WPARAM,
        lp: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_DESTROY => {
                KillTimer(hwnd, TIMER_REFRESH);
                PostQuitMessage(0);
                0
            }
            WM_TIMER if wp == TIMER_REFRESH => {
                with_tray(|st| st.refresh_data());
                0
            }
            WM_POWERBROADCAST => {
                with_tray(|st| match wp as u32 {
                    PBT_APMSUSPEND => {
                        st.system_awake = false;
                        st.sync_poll_timer();
                    }
                    PBT_APMRESUMESUSPEND | PBT_APMRESUMEAUTOMATIC => {
                        st.system_awake = true;
                        st.sync_poll_timer();
                        st.refresh_data();
                    }
                    PBT_POWERSETTINGCHANGE if lp != 0 => {
                        let setting = &*(lp as *const POWERBROADCAST_SETTING);
                        let val = if setting.DataLength >= 4 {
                            let bytes = std::slice::from_raw_parts(setting.Data.as_ptr(), 4);
                            u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
                        } else if setting.DataLength >= 1 {
                            setting.Data[0] as u32
                        } else {
                            0
                        };
                        if guid_eq(&setting.PowerSetting, &GUID_CONSOLE_DISPLAY_STATE) {
                            let was_on = st.display_on;
                            st.display_on = val != 0;
                            st.sync_poll_timer();
                            if !was_on && st.display_on {
                                st.refresh_data();
                            }
                        } else if guid_eq(&setting.PowerSetting, &GUID_ACDC_POWER_SOURCE) {
                            st.on_battery = val == 1;
                            st.sync_poll_timer();
                        }
                    }
                    _ => {}
                });
                1
            }
            WM_TRAYICON => {
                let ev = (lp as usize & 0xFFFF) as u32;
                if ev == WM_LBUTTONUP {
                    let visible = with_tray(|st| st.popup_visible).unwrap_or(false);
                    if visible {
                        hide_popup_outer();
                    } else {
                        show_popup_outer();
                    }
                } else if ev == WM_RBUTTONUP {
                    let mut pt = POINT { x: 0, y: 0 };
                    GetCursorPos(&mut pt);
                    let menu = CreatePopupMenu();
                    let v = to_wide(&format!("MultiClock Tray v{}", env!("CARGO_PKG_VERSION")));
                    let d = to_wide("Open Dashboard");
                    let r = to_wide("Restart");
                    let e = to_wide("Exit");
                    AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, v.as_ptr());
                    AppendMenuW(menu, MF_SEPARATOR, 0, null());
                    AppendMenuW(menu, MF_STRING, MENU_DASHBOARD, d.as_ptr());
                    AppendMenuW(menu, MF_SEPARATOR, 0, null());
                    AppendMenuW(menu, MF_STRING, MENU_RESTART, r.as_ptr());
                    AppendMenuW(menu, MF_STRING, MENU_EXIT, e.as_ptr());
                    SetForegroundWindow(hwnd);
                    TrackPopupMenu(menu, TPM_RIGHTBUTTON, pt.x, pt.y, 0, hwnd, null());
                    DestroyMenu(menu);
                }
                0
            }
            WM_COMMAND => {
                match wp & 0xFFFF {
                    MENU_EXIT => {
                        DestroyWindow(hwnd);
                    }
                    MENU_DASHBOARD => {
                        with_tray(|st| st.open_dashboard());
                    }
                    MENU_RESTART => restart_app(hwnd),
                    _ => {}
                }
                0
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }

    unsafe extern "system" fn popup_wnd_proc(
        hwnd: HWND,
        msg: u32,
        wp: WPARAM,
        lp: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_ACTIVATE => {
                if (wp & 0xFFFF) == 0 {
                    hide_popup_outer();
                }
                0
            }
            WM_MEASUREITEM => {
                let mis = &mut *(lp as *mut MEASUREITEMSTRUCT);
                if mis.CtlID == IDC_TIMER_LIST as u32 || mis.CtlID == 0 {
                    mis.itemHeight = CARD_H;
                }
                1
            }
            WM_DRAWITEM => {
                let dis = &*(lp as *const DRAWITEMSTRUCT);
                if dis.CtlID == IDC_TIMER_LIST as u32 && dis.itemID != u32::MAX {
                    with_tray(|st| draw_timer_card(st, dis));
                }
                1
            }
            WM_COMMAND => {
                let id = (wp & 0xFFFF) as i32;
                let notify = ((wp >> 16) & 0xFFFF) as u16;
                with_tray(|st| match id {
                    IDC_TAB_RUNNING => st.switch_tab(Tab::Running),
                    IDC_TAB_NEW => st.switch_tab(Tab::NewTimer),
                    IDC_REFRESH_BTN => st.refresh_data(),
                    IDC_DASHBOARD_BTN => st.open_dashboard(),
                    IDC_EDIT_CANCEL => st.hide_edit_panel(),
                    IDC_TIMER_LIST => {
                        let sel = SendMessageW(st.timer_list, LB_GETCURSEL, 0, 0);
                        if sel >= 0 {
                            let idx = sel as usize;
                            if notify == 1 {
                                if let Some(t) = st.timers.get(idx) {
                                    set_window_text(
                                        st.btn_pause,
                                        if t.status == "paused" {
                                            "Resume"
                                        } else {
                                            "Pause"
                                        },
                                    );
                                }
                            } else if notify == 2 {
                                st.show_edit_panel(idx);
                            }
                        }
                    }
                    IDC_STOP_BTN => {
                        let sel = SendMessageW(st.timer_list, LB_GETCURSEL, 0, 0);
                        if sel >= 0 {
                            if let (Some(c), Some(t)) = (&st.client, st.timers.get(sel as usize)) {
                                match c.stop_timer(&t.timer_id) {
                                    Ok(_) => set_window_text(st.lbl_status, "Timer stopped."),
                                    Err(_) => {
                                        set_window_text(st.lbl_status, "Failed to stop timer.")
                                    }
                                }
                                st.refresh_data();
                            }
                        }
                    }
                    IDC_PAUSE_BTN => {
                        let sel = SendMessageW(st.timer_list, LB_GETCURSEL, 0, 0);
                        if sel >= 0 {
                            if let (Some(c), Some(t)) = (&st.client, st.timers.get(sel as usize)) {
                                let res = if t.status == "paused" {
                                    c.resume_timer(&t.timer_id).map(|_| "Timer resumed")
                                } else {
                                    c.pause_timer(&t.timer_id).map(|_| "Timer paused")
                                };
                                match res {
                                    Ok(msg) => set_window_text(st.lbl_status, msg),
                                    Err(_) => set_window_text(st.lbl_status, "Action failed"),
                                }
                                st.refresh_data();
                            }
                        }
                    }
                    IDC_EDIT_SAVE => {
                        if let (Some(c), Some(tid)) = (&st.client, st.editing_timer_id.clone()) {
                            let desc = read_window_text(st.edit_timer_desc);
                            let notes = read_window_text(st.edit_timer_notes);
                            let rate: f64 =
                                read_window_text(st.edit_timer_rate).parse().unwrap_or(0.0);
                            if !desc.trim().is_empty() {
                                let _ = c.edit_timer(
                                    &tid,
                                    Some(desc.trim()),
                                    Some(notes.trim()),
                                    Some(rate),
                                );
                                st.hide_edit_panel();
                                st.refresh_data();
                            }
                        }
                    }
                    IDC_START_BTN => {
                        let _ = SendMessageW(st.combo_client, CB_GETCURSEL, 0, 0);
                        let client_name = read_window_text(st.combo_client);
                        let desc = read_window_text(st.edit_desc);
                        if !client_name.trim().is_empty() && !desc.trim().is_empty() {
                            let rate = st
                                .clients
                                .iter()
                                .find(|c| c.name == client_name.trim())
                                .and_then(|c| c.default_hourly_rate)
                                .unwrap_or(0.0);
                            if let Some(c) = &st.client {
                                if c.start_timer(client_name.trim(), desc.trim(), rate, None)
                                    .is_ok()
                                {
                                    set_window_text(st.edit_desc, "");
                                    st.show_balloon(
                                        "Timer Started",
                                        &format!("{} - {}", client_name.trim(), desc.trim()),
                                    );
                                    st.switch_tab(Tab::Running);
                                    st.refresh_data();
                                }
                            }
                        }
                    }
                    _ => {}
                });
                0
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn create_ctrl(
        hinst: HINSTANCE,
        class: &str,
        text: &str,
        style: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        parent: HWND,
        id: i32,
    ) -> HWND {
        let wc = to_wide(class);
        let wt = to_wide(text);
        let hwnd = CreateWindowExW(
            0,
            wc.as_ptr(),
            wt.as_ptr(),
            style,
            x,
            y,
            w,
            h,
            parent,
            null_mut(),
            hinst,
            null(),
        );
        if !hwnd.is_null() && id >= 0 {
            SetWindowLongPtrW(hwnd, GWLP_ID, id as isize);
        }
        hwnd
    }

    pub fn run() {
        enable_eco_qos();
        let client = Config::load_from_env_and_disk().ok().map(ApiClient::new);

        unsafe {
            let hinst = GetModuleHandleW(null());
            let face = to_wide("Segoe UI");
            let font = CreateFontW(-14, 0, 0, 0, 400, 0, 0, 0, 0, 0, 0, 0, 0, face.as_ptr());
            let font_bold = CreateFontW(-14, 0, 0, 0, 700, 0, 0, 0, 0, 0, 0, 0, 0, face.as_ptr());
            let font_small = CreateFontW(-11, 0, 0, 0, 400, 0, 0, 0, 0, 0, 0, 0, 0, face.as_ptr());

            let main_cls = to_wide("MultiClockMain");
            let pop_cls = to_wide("MultiClockPopup");
            let mut wc: WNDCLASSEXW = std::mem::zeroed();
            wc.cbSize = std::mem::size_of::<WNDCLASSEXW>() as u32;
            wc.lpfnWndProc = Some(main_wnd_proc);
            wc.hInstance = hinst;
            wc.lpszClassName = main_cls.as_ptr();
            RegisterClassExW(&wc);

            let mut pc: WNDCLASSEXW = std::mem::zeroed();
            pc.cbSize = std::mem::size_of::<WNDCLASSEXW>() as u32;
            pc.lpfnWndProc = Some(popup_wnd_proc);
            pc.hInstance = hinst;
            pc.hbrBackground = (COLOR_BTNFACE as usize + 1) as HBRUSH;
            pc.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
            pc.lpszClassName = pop_cls.as_ptr();
            RegisterClassExW(&pc);

            let title = to_wide("MultiClock");
            let main_hwnd = CreateWindowExW(
                0,
                main_cls.as_ptr(),
                title.as_ptr(),
                0,
                0,
                0,
                0,
                0,
                null_mut(),
                null_mut(),
                hinst,
                null(),
            );
            let popup_hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
                pop_cls.as_ptr(),
                title.as_ptr(),
                WS_POPUP | WS_CAPTION | WS_SYSMENU,
                0,
                0,
                POPUP_W,
                POPUP_H,
                null_mut(),
                null_mut(),
                hinst,
                null(),
            );
            if main_hwnd.is_null() || popup_hwnd.is_null() {
                return;
            }

            let half_w = (POPUP_W - MARGIN * 3) / 2;
            let content_y = MARGIN + TAB_H + MARGIN;
            let content_w = POPUP_W - MARGIN * 2 - 16;
            let list_h = POPUP_H - content_y - BTN_H - MARGIN * 3 - 40 - BTN_H - MARGIN;
            let btn_y = content_y + list_h + MARGIN;
            let btn_w3 = (content_w - MARGIN * 2) / 3;
            let dash_y = btn_y + BTN_H + 4 + 18 + MARGIN;
            let save_w = (content_w - MARGIN) / 2;

            let btn_running = create_ctrl(
                hinst,
                "BUTTON",
                "Running Timers",
                WS_CHILD | WS_VISIBLE | BS_PUSHBUTTON as u32 | BS_FLAT as u32,
                MARGIN,
                MARGIN,
                half_w,
                TAB_H,
                popup_hwnd,
                IDC_TAB_RUNNING,
            );
            let btn_new = create_ctrl(
                hinst,
                "BUTTON",
                "New Timer",
                WS_CHILD | WS_VISIBLE | BS_PUSHBUTTON as u32 | BS_FLAT as u32,
                MARGIN * 2 + half_w,
                MARGIN,
                half_w,
                TAB_H,
                popup_hwnd,
                IDC_TAB_NEW,
            );
            let timer_list = create_ctrl(
                hinst,
                "LISTBOX",
                "",
                WS_CHILD
                    | WS_VISIBLE
                    | WS_BORDER
                    | WS_VSCROLL
                    | LBS_NOTIFY as u32
                    | LBS_HASSTRINGS as u32
                    | LBS_NOINTEGRALHEIGHT as u32
                    | LBS_OWNERDRAWFIXED as u32,
                MARGIN,
                content_y,
                content_w,
                list_h,
                popup_hwnd,
                IDC_TIMER_LIST,
            );
            let btn_stop = create_ctrl(
                hinst,
                "BUTTON",
                "Stop",
                WS_CHILD | WS_VISIBLE | BS_PUSHBUTTON as u32,
                MARGIN,
                btn_y,
                btn_w3,
                BTN_H,
                popup_hwnd,
                IDC_STOP_BTN,
            );
            let btn_pause = create_ctrl(
                hinst,
                "BUTTON",
                "Pause",
                WS_CHILD | WS_VISIBLE | BS_PUSHBUTTON as u32,
                MARGIN + btn_w3 + MARGIN,
                btn_y,
                btn_w3,
                BTN_H,
                popup_hwnd,
                IDC_PAUSE_BTN,
            );
            let btn_refresh = create_ctrl(
                hinst,
                "BUTTON",
                "Refresh",
                WS_CHILD | WS_VISIBLE | BS_PUSHBUTTON as u32,
                MARGIN + (btn_w3 + MARGIN) * 2,
                btn_y,
                btn_w3,
                BTN_H,
                popup_hwnd,
                IDC_REFRESH_BTN,
            );
            let lbl_status = create_ctrl(
                hinst,
                "STATIC",
                "",
                WS_CHILD | WS_VISIBLE | SS_LEFT,
                MARGIN,
                btn_y + BTN_H + 4,
                content_w,
                18,
                popup_hwnd,
                IDC_STATUS_LABEL,
            );
            let btn_dashboard = create_ctrl(
                hinst,
                "BUTTON",
                "Open Dashboard",
                WS_CHILD | WS_VISIBLE | BS_PUSHBUTTON as u32,
                MARGIN,
                dash_y,
                content_w,
                BTN_H,
                popup_hwnd,
                IDC_DASHBOARD_BTN,
            );

            let lbl_edit_desc = create_ctrl(
                hinst,
                "STATIC",
                "Description:",
                WS_CHILD | SS_LEFT,
                MARGIN,
                content_y,
                content_w,
                16,
                popup_hwnd,
                -1,
            );
            let edit_timer_desc = create_ctrl(
                hinst,
                "EDIT",
                "",
                WS_CHILD | WS_BORDER | ES_AUTOHSCROLL as u32 | WS_TABSTOP,
                MARGIN,
                content_y + 18,
                content_w,
                CTRL_H,
                popup_hwnd,
                IDC_EDIT_DESC,
            );
            let lbl_edit_notes = create_ctrl(
                hinst,
                "STATIC",
                "Notes:",
                WS_CHILD | SS_LEFT,
                MARGIN,
                content_y + 52,
                content_w,
                16,
                popup_hwnd,
                -1,
            );
            let edit_timer_notes = create_ctrl(
                hinst,
                "EDIT",
                "",
                WS_CHILD | WS_BORDER | ES_AUTOHSCROLL as u32 | WS_TABSTOP,
                MARGIN,
                content_y + 70,
                content_w,
                CTRL_H,
                popup_hwnd,
                IDC_EDIT_NOTES,
            );
            let lbl_edit_rate = create_ctrl(
                hinst,
                "STATIC",
                "Rate ($/hr):",
                WS_CHILD | SS_LEFT,
                MARGIN,
                content_y + 104,
                content_w,
                16,
                popup_hwnd,
                -1,
            );
            let edit_timer_rate = create_ctrl(
                hinst,
                "EDIT",
                "",
                WS_CHILD | WS_BORDER | ES_AUTOHSCROLL as u32 | WS_TABSTOP,
                MARGIN,
                content_y + 122,
                content_w,
                CTRL_H,
                popup_hwnd,
                IDC_EDIT_RATE,
            );
            let btn_edit_save = create_ctrl(
                hinst,
                "BUTTON",
                "Save",
                WS_CHILD | BS_PUSHBUTTON as u32,
                MARGIN,
                content_y + 160,
                save_w,
                BTN_H,
                popup_hwnd,
                IDC_EDIT_SAVE,
            );
            let btn_edit_cancel = create_ctrl(
                hinst,
                "BUTTON",
                "Cancel",
                WS_CHILD | BS_PUSHBUTTON as u32,
                MARGIN + save_w + MARGIN,
                content_y + 160,
                save_w,
                BTN_H,
                popup_hwnd,
                IDC_EDIT_CANCEL,
            );

            let lbl_client = create_ctrl(
                hinst,
                "STATIC",
                "Client:",
                WS_CHILD | SS_LEFT,
                MARGIN,
                content_y,
                content_w,
                18,
                popup_hwnd,
                -1,
            );
            let combo_client = create_ctrl(
                hinst,
                "COMBOBOX",
                "",
                WS_CHILD
                    | CBS_DROPDOWN as u32
                    | CBS_AUTOHSCROLL as u32
                    | CBS_SORT as u32
                    | CBS_HASSTRINGS as u32
                    | WS_VSCROLL,
                MARGIN,
                content_y + 20,
                content_w,
                200,
                popup_hwnd,
                IDC_CLIENT_COMBO,
            );
            let lbl_desc = create_ctrl(
                hinst,
                "STATIC",
                "Description:",
                WS_CHILD | SS_LEFT,
                MARGIN,
                content_y + 60,
                content_w,
                18,
                popup_hwnd,
                -1,
            );
            let edit_desc = create_ctrl(
                hinst,
                "EDIT",
                "",
                WS_CHILD | WS_BORDER | ES_AUTOHSCROLL as u32 | WS_TABSTOP,
                MARGIN,
                content_y + 80,
                content_w,
                CTRL_H,
                popup_hwnd,
                IDC_DESC_EDIT,
            );
            let btn_start = create_ctrl(
                hinst,
                "BUTTON",
                "Start Timer",
                WS_CHILD | BS_DEFPUSHBUTTON as u32,
                MARGIN,
                content_y + 120,
                content_w,
                BTN_H + 4,
                popup_hwnd,
                IDC_START_BTN,
            );

            for h in [
                btn_running,
                btn_new,
                timer_list,
                btn_stop,
                btn_pause,
                btn_refresh,
                combo_client,
                edit_desc,
                btn_start,
                lbl_client,
                lbl_desc,
                lbl_status,
                btn_dashboard,
            ] {
                SendMessageW(h, WM_SETFONT, font as usize, 1);
            }

            let clock_icon = create_clock_icon(hinst);
            let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
            nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = main_hwnd;
            nid.uID = 1;
            nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
            nid.uCallbackMessage = WM_TRAYICON;
            nid.hIcon = if !clock_icon.is_null() {
                clock_icon
            } else {
                LoadIconW(null_mut(), IDI_APPLICATION)
            };
            let tip = to_wide("MultiClock");
            nid.szTip[..tip.len()].copy_from_slice(&tip);
            Shell_NotifyIconW(NIM_ADD, &nid);

            let p_disp: HPOWERNOTIFY =
                RegisterPowerSettingNotification(main_hwnd, &GUID_CONSOLE_DISPLAY_STATE, 0);
            let p_acdc: HPOWERNOTIFY =
                RegisterPowerSettingNotification(main_hwnd, &GUID_ACDC_POWER_SOURCE, 0);

            TRAY.with(|c| {
                *c.borrow_mut() = Some(TrayState {
                    main_hwnd,
                    popup_hwnd,
                    popup_visible: false,
                    active_tab: Tab::Running,
                    font,
                    font_bold,
                    font_small,
                    btn_running,
                    btn_new,
                    timer_list,
                    btn_stop,
                    btn_pause,
                    btn_refresh,
                    combo_client,
                    edit_desc,
                    btn_start,
                    lbl_client,
                    lbl_desc,
                    lbl_status,
                    btn_dashboard,
                    lbl_edit_desc,
                    edit_timer_desc,
                    lbl_edit_notes,
                    edit_timer_notes,
                    lbl_edit_rate,
                    edit_timer_rate,
                    btn_edit_save,
                    btn_edit_cancel,
                    editing_timer_id: None,
                    client,
                    timers: Vec::new(),
                    clients: Vec::new(),
                    prev_timer_count: 0,
                    clock_icon,
                    count_icons: [null_mut(); 10],
                    last_tray_count: None,
                    nid,
                    display_on: true,
                    system_awake: true,
                    on_battery: is_on_battery(),
                    timer_armed: false,
                });
            });

            with_tray(|st| {
                st.sync_poll_timer();
                st.refresh_data();
            });

            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }

            if p_disp != 0 {
                UnregisterPowerSettingNotification(p_disp);
            }
            if p_acdc != 0 {
                UnregisterPowerSettingNotification(p_acdc);
            }
            with_tray(|st| {
                Shell_NotifyIconW(NIM_DELETE, &st.nid);
                for icon in st.count_icons {
                    if !icon.is_null() {
                        DestroyIcon(icon);
                    }
                }
                if !st.clock_icon.is_null() {
                    DestroyIcon(st.clock_icon);
                }
                DeleteObject(st.font);
                DeleteObject(st.font_bold);
                DeleteObject(st.font_small);
            });
        }
    }
}
