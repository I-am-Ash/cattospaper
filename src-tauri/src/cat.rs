//! A tiny pixel cat above the taskbar: one click-through window, no WebView2.
use crate::dog;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use windows::core::w;
use windows::Win32::Foundation::{COLORREF, HWND, POINT, RECT, SIZE};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows::Win32::UI::Shell::{
    SHQueryUserNotificationState, QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN,
};
use windows::Win32::UI::WindowsAndMessaging::*;

pub static SHOW: AtomicBool = AtomicBool::new(true);
pub static DOG: AtomicBool = AtomicBool::new(false);

const W: usize = 16;
const H: usize = 12;
const SCALE: usize = 4;

// # body, o eye, . clear. Drawn facing right.
const SIT: [&str; H] = [
    "................", ".........#...#..", ".........##.##..", ".........#####..",
    ".........#o#o#..", ".#.......#####..", "#.........###...", "#.....#######...",
    ".#...########...", "..###########...", ".....########...", ".....##...##....",
];
const STEP: [&str; H] = [
    "................", ".........#...#..", ".........##.##..", ".........#####..",
    ".........#o#o#..", "#........#####..", ".#........###...", "..#...#######...",
    "...##########...", ".....########...", "....##.....##...", "....#.......#...",
];
const SLEEP: [&str; H] = [
    "................", "................", "................", "................",
    "................", ".........#...#..", ".........##.##..", ".....#########..",
    "...###########..", "..############..", "..#..#########..", "...###########..",
];

pub fn start() {
    std::thread::spawn(|| {
        if let Err(err) = unsafe { run() } {
            eprintln!("Cattos Paper: the cat couldn't start: {err}");
        }
    });
}

unsafe fn run() -> windows::core::Result<()> {
    let window = CreateWindowExW(
        WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
        w!("STATIC"),
        w!("Cattos Paper cat"),
        WS_POPUP,
        0,
        0,
        0,
        0,
        None,
        None,
        None,
        None,
    )?;

    let (mut tick, mut offset, mut left) = (0u32, 0i32, true);
    let mut drawn = None;
    let mut message = MSG::default();
    loop {
        while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
            DispatchMessageW(&message);
        }
        std::thread::sleep(Duration::from_millis(250));
        tick = tick.wrapping_add(1);

        let busy = SHQueryUserNotificationState().is_ok_and(|state| {
            [QUNS_BUSY, QUNS_RUNNING_D3D_FULL_SCREEN, QUNS_PRESENTATION_MODE].contains(&state)
        });
        if busy || !SHOW.load(Ordering::Relaxed) {
            let _ = ShowWindow(window, SW_HIDE);
            drawn = None;
            continue;
        }

        let mut input = LASTINPUTINFO {
            cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
            dwTime: 0,
        };
        let idle = GetLastInputInfo(&mut input).as_bool()
            && GetTickCount().wrapping_sub(input.dwTime) > 60_000;

        // Every 30 s the cat strolls for 8 s, turning round at the ends.
        let walking = !idle && tick % 120 < 32;
        let sprite = if DOG.load(Ordering::Relaxed) {
            if idle {
                &dog::SLEEP
            } else if tick % 2 == 0 {
                &dog::WAG
            } else {
                &dog::SIT
            }
        } else if idle {
            &SLEEP
        } else if walking && tick % 2 == 0 {
            &STEP
        } else {
            &SIT
        };
        if walking {
            offset += if left { 6 } else { -6 };
            if offset >= 300 {
                left = false;
            } else if offset <= 0 {
                left = true;
            }
        }
        let blink = !idle && !walking && tick % 20 == 0;

        let mut work = RECT::default();
        SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some(&mut work as *mut RECT as *mut _),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )?;
        let at = POINT {
            x: work.right - (W * SCALE) as i32 - 24 - offset,
            y: work.bottom - (H * SCALE) as i32,
        };

        // Redraw only when something visibly changed.
        let frame = (sprite.as_ptr(), at.x, at.y, left, blink);
        if drawn != Some(frame) {
            draw(window, sprite, at, left, blink)?;
            let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
            drawn = Some(frame);
        }
    }
}

unsafe fn draw(
    window: HWND,
    sprite: &[&str; H],
    at: POINT,
    flip: bool,
    blink: bool,
) -> windows::core::Result<()> {
    let (width, height) = (W * SCALE, H * SCALE);
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width as i32,
            biHeight: -(height as i32),
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        },
        ..Default::default()
    };
    let dc = CreateCompatibleDC(None);
    let mut bits = std::ptr::null_mut();
    let bitmap = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0)?;
    let previous = SelectObject(dc, bitmap.into());
    let pixels = std::slice::from_raw_parts_mut(bits as *mut u32, width * height);
    for (index, pixel) in pixels.iter_mut().enumerate() {
        let (x, y) = (index % width / SCALE, index / width / SCALE);
        let x = if flip { W - 1 - x } else { x };
        *pixel = match sprite[y].as_bytes()[x] {
            b'o' if !blink => 0xFFD8F36B,
            b'#' | b'o' => 0xFF2B2F27,
            _ => 0,
        };
    }
    let blend = BLENDFUNCTION {
        BlendOp: AC_SRC_OVER as u8,
        BlendFlags: 0,
        SourceConstantAlpha: 255,
        AlphaFormat: AC_SRC_ALPHA as u8,
    };
    let size = SIZE {
        cx: width as i32,
        cy: height as i32,
    };
    let result = UpdateLayeredWindow(
        window,
        None,
        Some(&at),
        Some(&size),
        Some(dc),
        Some(&POINT::default()),
        COLORREF(0),
        Some(&blend),
        ULW_ALPHA,
    );
    SelectObject(dc, previous);
    let _ = DeleteObject(bitmap.into());
    let _ = DeleteDC(dc);
    result
}
