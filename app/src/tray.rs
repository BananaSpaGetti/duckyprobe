// SPDX-FileCopyrightText: 2026 BananaSpaGetti
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7: see NOTICE

use crate::kit::Kit;
use std::ptr::{null, null_mut};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub const CLASS: &str = "DuckyProbeTray";
pub const BOX: &str = "DuckyProbe message";
const CLICKED: u32 = WM_APP + 1;
pub const QUIT: u32 = WM_APP + 2;
const NOTICE: u32 = WM_APP + 3;
const OPEN_ITEM: usize = 1;
const QUIT_ITEM: usize = 2;

struct Place {
    kit: Kit,
    main: isize,
    icon: isize,
}

static PLACE: OnceLock<Place> = OnceLock::new();
static BAR_IS_BACK: AtomicU32 = AtomicU32::new(0);
static LEAVING: AtomicBool = AtomicBool::new(false);

fn w(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn fill(to: &mut [u16], text: &str) {
    for (a, b) in to.iter_mut().zip(w(text)) {
        *a = b;
    }
}

pub fn start(kit: Kit, main: HWND) {
    let main = main as isize;
    std::thread::spawn(move || unsafe {
        let me = GetModuleHandleW(null());
        let class = w(CLASS);
        let c = WNDCLASSW { lpfnWndProc: Some(hear), hInstance: me, lpszClassName: class.as_ptr(), ..std::mem::zeroed() };
        RegisterClassW(&c);
        BAR_IS_BACK.store(RegisterWindowMessageW(w("TaskbarCreated").as_ptr()), Relaxed);
        let window = CreateWindowExW(0, class.as_ptr(), null(), WS_OVERLAPPED, 0, 0, 0, 0, null_mut(), null_mut(), me, null());
        let _ = PLACE.set(Place { kit, main, icon: window as isize });
        put(NIM_ADD, "");
        let mut m = std::mem::zeroed();
        while GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
            DispatchMessageW(&m);
        }
    });
}

fn put(what: u32, notice: &str) {
    let Some(p) = PLACE.get() else { return };
    unsafe {
        let mut d: NOTIFYICONDATAW = std::mem::zeroed();
        d.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        d.hWnd = p.icon as HWND;
        d.uID = 1;
        d.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        d.uCallbackMessage = CLICKED;
        let (x, y) = (GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON));
        d.hIcon = LoadImageW(GetModuleHandleW(null()), 1 as _, IMAGE_ICON, x, y, LR_SHARED) as _;
        fill(&mut d.szTip, "DuckyProbe");
        if !notice.is_empty() {
            d.uFlags |= NIF_INFO;
            d.dwInfoFlags = NIIF_USER;
            fill(&mut d.szInfoTitle, "DuckyProbe is still running");
            fill(&mut d.szInfo, notice);
        }
        Shell_NotifyIconW(what, &d);
    }
}

pub fn gone() {
    put(NIM_DELETE, "");
}

pub fn shown(window: HWND) -> bool {
    unsafe { IsWindowVisible(window) != 0 }
}

pub fn hide(window: HWND) {
    unsafe { ShowWindow(window, SW_HIDE) };
}

pub fn bring(window: HWND) {
    unsafe {
        ShowWindow(window, if IsIconic(window) != 0 { SW_RESTORE } else { SW_SHOW });
        SetForegroundWindow(window);
    }
}

pub fn tuck_away(window: HWND) {
    hide(window);
    unsafe {
        let mut r = std::mem::zeroed();
        GetWindowRect(window, &mut r);
        let (x, y) = ((GetSystemMetrics(SM_CXSCREEN) - (r.right - r.left)) / 2, (GetSystemMetrics(SM_CYSCREEN) - (r.bottom - r.top)) / 2);
        SetWindowPos(window, null_mut(), x.max(0), y.max(0), 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
    }
}

pub fn say_where() {
    send(NOTICE);
}

pub fn quit() {
    send(QUIT);
}

fn send(what: u32) {
    if let Some(p) = PLACE.get() {
        unsafe { PostMessageW(p.icon as HWND, what, 0, 0) };
    }
}

#[cfg(test)]
pub fn sure(question: &str) -> bool {
    crate::fake::show(question);
    crate::fake::YES.load(Relaxed)
}

#[cfg(not(test))]
pub fn sure(question: &str) -> bool {
    unsafe { MessageBoxW(null_mut(), w(question).as_ptr(), w(BOX).as_ptr(), MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2 | MB_SETFOREGROUND) == IDYES }
}

fn leave(p: &'static Place) {
    if LEAVING.swap(true, Relaxed) {
        return;
    }
    std::thread::spawn(move || {
        if p.kit.running() && p.kit.testing() {
            if !sure("A test is not finished. It waits until you open DuckyProbe again.\n\nQuit DuckyProbe?") {
                LEAVING.store(false, Relaxed);
                return;
            }
        }
        unsafe { SetWindowTextW(p.main as HWND, w("").as_ptr()) };
        hide(p.main as HWND);
        gone();
        let _ = p.kit.stop();
        crate::update::exit();
    });
}

unsafe fn menu(window: HWND) -> usize {
    unsafe {
        let m = CreatePopupMenu();
        AppendMenuW(m, MF_STRING, OPEN_ITEM, w("Open DuckyProbe").as_ptr());
        AppendMenuW(m, MF_SEPARATOR, 0, null());
        AppendMenuW(m, MF_STRING, QUIT_ITEM, w("Quit").as_ptr());
        SetMenuDefaultItem(m, OPEN_ITEM as u32, 0);
        let mut at = POINT { x: 0, y: 0 };
        GetCursorPos(&mut at);
        SetForegroundWindow(window);
        let picked = TrackPopupMenu(m, TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON, at.x, at.y, 0, window, null());
        PostMessageW(window, WM_NULL, 0, 0);
        DestroyMenu(m);
        picked as usize
    }
}

unsafe extern "system" fn hear(window: HWND, what: u32, one: WPARAM, two: LPARAM) -> LRESULT {
    let Some(p) = PLACE.get() else { return unsafe { DefWindowProcW(window, what, one, two) } };
    match what {
        CLICKED if two as u32 == WM_LBUTTONUP || two as u32 == NIN_BALLOONUSERCLICK => bring(p.main as HWND),
        CLICKED if two as u32 == WM_RBUTTONUP => match unsafe { menu(window) } {
            OPEN_ITEM => bring(p.main as HWND),
            QUIT_ITEM => leave(p),
            _ => {}
        },
        QUIT if one == 1 => {
            gone();
            crate::update::exit();
        }
        QUIT => leave(p),
        NOTICE => put(NIM_MODIFY, "To quit, right-click this icon next to the clock."),
        _ if what != 0 && what == BAR_IS_BACK.load(Relaxed) => put(NIM_ADD, ""),
        _ => return unsafe { DefWindowProcW(window, what, one, two) },
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_end_where_they_should() {
        let mut to = [9u16; 8];
        fill(&mut to, "กข");
        assert_eq!(to, [0x0e01, 0x0e02, 0, 9, 9, 9, 9, 9]);
        assert_eq!(w("a"), [97, 0]);
        assert_eq!(w(""), [0]);
    }

    #[test]
    fn without_an_icon_nothing_is_sent() {
        assert!(PLACE.get().is_none());
        say_where();
        quit();
        gone();
        assert!(!LEAVING.load(Relaxed) && !shown(null_mut()));
        assert_eq!(unsafe { hear(null_mut(), NOTICE, 0, 0) }, 0);
    }

    #[test]
    fn a_window_of_another_folder_is_not_closed() {
        let (mine, other) = (crate::fake::folder("mine"), crate::fake::folder("other"));
        for d in [&mine, &other] {
            std::fs::copy(std::env::current_exe().unwrap(), d.join(crate::update::FILE)).unwrap();
        }
        let start = |d: &std::path::Path| std::process::Command::new(d.join(crate::update::FILE)).args(["--ignored", "--exact", "tray::tests::a_window_for_the_test_above"]).stdout(std::process::Stdio::null()).spawn().unwrap();
        let (mut a, mut b) = (start(&mine), start(&other));
        for d in [&mine, &other] {
            for turn in 0.. {
                if !crate::app_window(d, Some(CLASS)).is_null() {
                    break;
                }
                assert!(turn < 100);
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
        }
        crate::close_other_window(&mine);
        assert!(crate::app_window(&mine, Some(CLASS)).is_null());
        assert!(a.wait().unwrap().success());
        assert!(!crate::app_window(&other, Some(CLASS)).is_null() && b.try_wait().unwrap().is_none());
        crate::close_other_window(&other);
        assert!(b.wait().unwrap().success());
    }

    unsafe extern "system" fn until_quit(window: HWND, what: u32, one: WPARAM, two: LPARAM) -> LRESULT {
        if what == QUIT && one == 1 {
            std::process::exit(0);
        }
        unsafe { DefWindowProcW(window, what, one, two) }
    }

    #[test]
    #[ignore]
    fn a_window_for_the_test_above() {
        unsafe {
            let class = w(CLASS);
            let c = WNDCLASSW { lpfnWndProc: Some(until_quit), hInstance: GetModuleHandleW(null()), lpszClassName: class.as_ptr(), ..std::mem::zeroed() };
            RegisterClassW(&c);
            CreateWindowExW(0, class.as_ptr(), null(), WS_OVERLAPPED, 0, 0, 0, 0, null_mut(), null_mut(), c.hInstance, null());
            SetTimer(null_mut(), 0, 30_000, None);
            let mut m = std::mem::zeroed();
            while GetMessageW(&mut m, null_mut(), 0, 0) > 0 && m.message != WM_TIMER {
                DispatchMessageW(&m);
            }
        }
        std::process::exit(1);
    }
}
