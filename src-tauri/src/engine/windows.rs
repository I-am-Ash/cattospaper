//! Native Windows engine: Media Foundation MediaEngine rendering into
//! per-monitor child windows attached to the desktop WorkerW/Progman layer.

use super::{EnginePlatform, RetryBackoff};
use crate::model::{Assignment, FitMode, Monitor};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::core::{implement, w, BSTR, HSTRING, Interface, BOOL, PCWSTR, PWSTR};
use windows::Win32::Foundation::{
    COLORREF, E_FAIL, HINSTANCE, HMODULE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM,
};
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE_HARDWARE, D3D_FEATURE_LEVEL_10_0, D3D_FEATURE_LEVEL_10_1,
    D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_11_1,
};
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, ID3D11Multithread, D3D11_CREATE_DEVICE_BGRA_SUPPORT,
    D3D11_CREATE_DEVICE_VIDEO_SUPPORT, D3D11_SDK_VERSION,
};
use windows::Win32::Graphics::Gdi::{
    CreateSolidBrush, DeleteObject, EnumDisplayDevicesW, EnumDisplayMonitors, GetMonitorInfoW,
    MapWindowPoints, MonitorFromWindow, DISPLAY_DEVICEW, HBRUSH, HDC, HGDIOBJ, HMONITOR,
    MONITORINFO, MONITORINFOEXW, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::Media::MediaFoundation::{
    IMFAttributes, IMFDXGIDeviceManager, IMFMediaEngine, IMFMediaEngineClassFactory,
    IMFMediaEngineNotify, IMFMediaEngineNotify_Impl, MFCreateAttributes, MFCreateDXGIDeviceManager,
    MFShutdown, MFStartup, CLSID_MFMediaEngineClassFactory, MFSTARTUP_FULL, MF_MEDIA_ENGINE_CALLBACK,
    MF_MEDIA_ENGINE_DXGI_MANAGER, MF_MEDIA_ENGINE_EVENT_ERROR, MF_MEDIA_ENGINE_FORCEMUTE,
    MF_MEDIA_ENGINE_PLAYBACK_HWND, MF_VERSION,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, CLSCTX_INPROC_SERVER,
    COINIT_MULTITHREADED,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{
    DesktopWallpaper, IDesktopWallpaper, UrlCreateFromPathW, DWPOS_FILL, DWPOS_FIT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, EnumWindows, FindWindowExW,
    FindWindowW, GetClassNameW, GetForegroundWindow, GetParent, GetWindowLongW, GetWindowRect,
    IsIconic, IsWindow, IsWindowVisible, IsZoomed, LoadCursorW, MoveWindow, PeekMessageW,
    RegisterClassExW, SendMessageTimeoutW, SetLayeredWindowAttributes, SetWindowPos, ShowWindow,
    TranslateMessage, UnregisterClassW, GWL_EXSTYLE, GWL_STYLE, HCURSOR, HICON, IDC_ARROW,
    LWA_ALPHA, MONITORINFOF_PRIMARY, MSG, PM_REMOVE, SMTO_NORMAL, SWP_NOACTIVATE,
    SW_SHOWNOACTIVATE, WINDOW_EX_STYLE, WNDCLASSEXW, WNDCLASS_STYLES, WS_CAPTION, WS_CHILD,
    WS_CLIPCHILDREN, WS_CLIPSIBLINGS, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP,
    WS_EX_TOOLWINDOW, WS_POPUP, WS_VISIBLE,
};

const CLASS_NAME: PCWSTR = w!("CattosPaperSurface");
const WM_SPAWN_WORKER: u32 = 0x052C;
const HOST_VERIFY_INTERVAL: Duration = Duration::from_secs(2);

pub struct Platform {
    instance: Option<HINSTANCE>,
    class_registered: bool,
    brush: Option<HBRUSH>,
    com_initialized: bool,
    mf_started: bool,
    started: bool,
    init_error: Option<String>,
    init_retry: RetryBackoff,
    factory: Option<IMFMediaEngineClassFactory>,
    manager: Option<IMFDXGIDeviceManager>,
    device: Option<ID3D11Device>,
    host: Option<DesktopHost>,
    host_retry: RetryBackoff,
    last_host_check: Instant,
    last_monitors: Vec<Monitor>,
    renderers: HashMap<String, Renderer>,
    /// Keep a bounded retry rate for temporarily unavailable media or desktop surfaces.
    failures: HashMap<String, RendererFailure>,
    /// Photos already handed to Windows, so each is set only once.
    photos: HashMap<String, (String, FitMode)>,
}

struct RendererFailure {
    path: String,
    fit: FitMode,
    message: String,
    retry: RetryBackoff,
}

#[derive(Clone, Copy)]
struct DesktopHost {
    progman: HWND,
    parent: HWND,
    def_view: HWND,
    def_view_parent: HWND,
    raised: bool,
    /// Sibling to insert below, or `None` to sit on top of `parent`'s children.
    insert_after: Option<HWND>,
}

struct Renderer {
    clip: HWND,
    video: HWND,
    engine: IMFMediaEngine,
    _notify: IMFMediaEngineNotify,
    error: Arc<Mutex<Option<String>>>,
    path: String,
    fit: FitMode,
    playing: bool,
    created_at: Instant,
    layout: Option<(u32, u32)>,
    /// Placement (parent coordinates) the clip window currently covers.
    rect: (i32, i32, i32, i32),
}

impl Drop for Renderer {
    fn drop(&mut self) {
        unsafe {
            let _ = self.engine.Pause();
            let _ = self.engine.Shutdown();
            let _ = DestroyWindow(self.clip);
        }
    }
}

#[implement(IMFMediaEngineNotify)]
struct Notify {
    error: Arc<Mutex<Option<String>>>,
}

impl IMFMediaEngineNotify_Impl for Notify_Impl {
    fn EventNotify(
        &self,
        event: u32,
        param1: usize,
        _param2: u32,
    ) -> windows::core::Result<()> {
        if event == MF_MEDIA_ENGINE_EVENT_ERROR.0 as u32 {
            let message = match param1 as i32 {
                1 => "Playback was interrupted.",
                2 => "Couldn't read this video file. Check that the drive is connected.",
                3 => "Couldn't decode this video. Try an H.264 MP4.",
                4 => "Unsupported video format. Try an H.264 MP4.",
                5 => "Encrypted videos can't be used as wallpapers.",
                _ => "This video couldn't be played.",
            };
            if let Ok(mut slot) = self.error.lock() {
                *slot = Some(message.to_string());
            }
        }
        Ok(())
    }
}

struct HostSearch {
    host: Option<HWND>,
    def_view: Option<HWND>,
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    DefWindowProcW(hwnd, message, wparam, lparam)
}

unsafe extern "system" fn enum_monitor(
    hmonitor: HMONITOR,
    _hdc: HDC,
    _clip: *mut RECT,
    lparam: LPARAM,
) -> BOOL {
    let found = &mut *(lparam.0 as *mut Vec<Monitor>);
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
    if GetMonitorInfoW(hmonitor, &mut info.monitorInfo as *mut MONITORINFO).as_bool() {
        let end = info
            .szDevice
            .iter()
            .position(|&unit| unit == 0)
            .unwrap_or(info.szDevice.len());
        let device = String::from_utf16_lossy(&info.szDevice[..end]);
        let trimmed = device.trim_start_matches("\\\\.\\");
        let number = trimmed
            .trim_start_matches("DISPLAY")
            .trim_start_matches("display");
        let rect = info.monitorInfo.rcMonitor;
        found.push(Monitor {
            // The device path survives reconnects; DISPLAYn numbers get reassigned.
            id: device_path(&info.szDevice).unwrap_or_else(|| trimmed.to_ascii_lowercase()),
            name: format!("Display {number}"),
            x: rect.left,
            y: rect.top,
            width: rect.right - rect.left,
            height: rect.bottom - rect.top,
            is_primary: info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
        });
    }
    BOOL(1)
}

fn is_photo(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    [".jpg", ".jpeg", ".png", ".bmp"]
        .iter()
        .any(|ext| lower.ends_with(ext))
}

/// Fill or fit is one setting for all monitors in Windows: the last one wins.
unsafe fn set_photo(monitor: &str, path: &str, fit: FitMode) -> windows::core::Result<()> {
    let desktop: IDesktopWallpaper = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL)?;
    desktop.SetPosition(if fit == FitMode::Cover {
        DWPOS_FILL
    } else {
        DWPOS_FIT
    })?;
    desktop.SetWallpaper(&HSTRING::from(monitor), &HSTRING::from(path))
}

unsafe fn device_path(adapter: &[u16]) -> Option<String> {
    let mut display = DISPLAY_DEVICEW {
        cb: std::mem::size_of::<DISPLAY_DEVICEW>() as u32,
        ..Default::default()
    };
    // 1 = EDD_GET_DEVICE_INTERFACE_NAME
    if !EnumDisplayDevicesW(PCWSTR(adapter.as_ptr()), 0, &mut display, 1).as_bool() {
        return None;
    }
    let end = display.DeviceID.iter().position(|&unit| unit == 0)?;
    (end > 0).then(|| String::from_utf16_lossy(&display.DeviceID[..end]))
}

unsafe extern "system" fn find_def_view(top: HWND, lparam: LPARAM) -> BOOL {
    let search = &mut *(lparam.0 as *mut HostSearch);
    if let Ok(def_view) = FindWindowExW(Some(top), None, w!("SHELLDLL_DefView"), None) {
        search.host = Some(top);
        search.def_view = Some(def_view);
        return BOOL(0);
    }
    BOOL(1)
}

type Graphics = (IMFMediaEngineClassFactory, IMFDXGIDeviceManager, ID3D11Device);

fn init_graphics() -> windows::core::Result<Graphics> {
    unsafe {
        let factory: IMFMediaEngineClassFactory =
            CoCreateInstance(&CLSID_MFMediaEngineClassFactory, None, CLSCTX_INPROC_SERVER)?;

        let levels = [
            D3D_FEATURE_LEVEL_11_1,
            D3D_FEATURE_LEVEL_11_0,
            D3D_FEATURE_LEVEL_10_1,
            D3D_FEATURE_LEVEL_10_0,
        ];
        let mut device: Option<ID3D11Device> = None;
        let mut context = None;
        D3D11CreateDevice(
            None,
            D3D_DRIVER_TYPE_HARDWARE,
            HMODULE(std::ptr::null_mut()),
            D3D11_CREATE_DEVICE_VIDEO_SUPPORT | D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            Some(&levels),
            D3D11_SDK_VERSION,
            Some(&mut device),
            None,
            Some(&mut context),
        )?;
        let device = device.ok_or_else(|| windows::core::Error::from_hresult(E_FAIL))?;
        if let Ok(multithread) = device.cast::<ID3D11Multithread>() {
            let _ = multithread.SetMultithreadProtected(true);
        }

        let mut reset_token = 0u32;
        let mut manager: Option<IMFDXGIDeviceManager> = None;
        MFCreateDXGIDeviceManager(&mut reset_token, &mut manager)?;
        let manager = manager.ok_or_else(|| windows::core::Error::from_hresult(E_FAIL))?;
        manager.ResetDevice(&device, reset_token)?;
        Ok((factory, manager, device))
    }
}

impl EnginePlatform for Platform {
    fn new() -> Self {
        let mut platform = Self {
            instance: None,
            class_registered: false,
            brush: None,
            com_initialized: false,
            mf_started: false,
            started: false,
            init_error: None,
            init_retry: RetryBackoff::default(),
            factory: None,
            manager: None,
            device: None,
            host: None,
            host_retry: RetryBackoff::default(),
            last_host_check: Instant::now(),
            last_monitors: Vec::new(),
            renderers: HashMap::new(),
            failures: HashMap::new(),
            photos: HashMap::new(),
        };

        // Only initialize COM at startup so photo-only mode uses near-zero RAM.
        if let Err(err) = platform.ensure_com() {
            platform.init_error = Some(err);
        }

        platform
    }

    fn running(&self) -> bool {
        self.started || self.com_initialized
    }

    fn monitors(&mut self) -> Vec<Monitor> {
        let mut found: Vec<Monitor> = Vec::new();
        unsafe {
            let _ = EnumDisplayMonitors(
                None,
                None,
                Some(enum_monitor),
                LPARAM(&mut found as *mut Vec<Monitor> as isize),
            );
        }
        found.sort_by(|a, b| {
            (!a.is_primary, a.x, a.y, &a.id).cmp(&(!b.is_primary, b.x, b.y, &b.id))
        });
        found
    }

    fn fullscreen(&self, monitors: &[Monitor]) -> Option<String> {
        unsafe {
            let window = GetForegroundWindow();
            if window.0.is_null() {
                return None;
            }
            if !IsWindowVisible(window).as_bool() || IsIconic(window).as_bool() {
                return None;
            }

            let mut class = [0u16; 64];
            let length = GetClassNameW(window, &mut class);
            if length > 0 {
                let name = String::from_utf16_lossy(&class[..length as usize]);
                if matches!(name.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd") {
                    return None;
                }
            }

            // A maximized captioned window is not fullscreen, even with no taskbar.
            if IsZoomed(window).as_bool()
                && GetWindowLongW(window, GWL_STYLE) as u32 & WS_CAPTION.0 == WS_CAPTION.0
            {
                return None;
            }

            let mut window_rect = RECT::default();
            if GetWindowRect(window, &mut window_rect).is_err() {
                return None;
            }
            if window_rect.right - window_rect.left < 2 || window_rect.bottom - window_rect.top < 2 {
                return None;
            }

            let hmonitor = MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST);
            let mut info: MONITORINFO = std::mem::zeroed();
            info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
            if !GetMonitorInfoW(hmonitor, &mut info).as_bool() {
                return None;
            }
            let monitor = info.rcMonitor;
            let covered = window_rect.left <= monitor.left
                && window_rect.top <= monitor.top
                && window_rect.right >= monitor.right
                && window_rect.bottom >= monitor.bottom;
            if !covered {
                return None;
            }

            // Match against the already-enumerated monitors slice (avoids EnumDisplayDevicesW).
            let width = monitor.right - monitor.left;
            let height = monitor.bottom - monitor.top;
            monitors
                .iter()
                .find(|m| {
                    m.x == monitor.left
                        && m.y == monitor.top
                        && m.width == width
                        && m.height == height
                })
                .map(|m| m.id.clone())
        }
    }

    fn apply(
        &mut self,
        monitors: &[Monitor],
        assignments: &HashMap<String, Assignment>,
        playing: bool,
        covered: Option<&str>,
    ) -> HashMap<String, String> {
        let mut errors = HashMap::new();

        // 1. Photos only need COM + Windows' built-in IDesktopWallpaper.
        if self.ensure_com().is_ok() {
            self.photos.retain(|id, (path, _)| {
                monitors.iter().any(|monitor| &monitor.id == id)
                    && assignments.get(id).and_then(|a| a.video_path.as_ref()) == Some(path)
            });
            for monitor in monitors {
                let Some(assignment) = assignments.get(&monitor.id) else {
                    continue;
                };
                let Some(path) = assignment.video_path.as_deref().filter(|p| is_photo(p)) else {
                    continue;
                };
                let wanted = (path.to_string(), assignment.fit);
                if self.photos.get(&monitor.id) != Some(&wanted) {
                    match unsafe { set_photo(&monitor.id, path, assignment.fit) } {
                        Ok(()) => {
                            self.photos.insert(monitor.id.clone(), wanted);
                        }
                        Err(err) => {
                            errors.insert(
                                monitor.id.clone(),
                                format!("Couldn't set this photo: {err}"),
                            );
                        }
                    }
                }
            }
        }

        // 2. Skip (or tear down) D3D11 + Media Foundation if no monitor uses video.
        let needs_video = monitors.iter().any(|monitor| {
            assignments
                .get(&monitor.id)
                .and_then(|a| a.video_path.as_deref())
                .is_some_and(|p| !is_photo(p))
        });
        if !needs_video {
            if self.started || self.mf_started || self.device.is_some() {
                self.release_video_engine();
            }
            self.last_monitors.clear();
            return errors;
        }

        // 3. Lazy-init or recover D3D11 + Media Foundation when video is active.
        let lost = self
            .device
            .as_ref()
            .is_some_and(|device| unsafe { device.GetDeviceRemovedReason() }.is_err());
        if lost {
            self.release_video_engine();
        }
        self.retry_initialize();

        if !self.started {
            let reason = self.init_error.as_deref().unwrap_or("initializing");
            for (id, assignment) in assignments {
                if assignment.video_path.as_deref().is_some_and(|path| !is_photo(path)) {
                    errors.insert(
                        id.clone(),
                        format!("Playback engine unavailable: {reason} (retrying)"),
                    );
                }
            }
            return errors;
        }

        // 4. Verify desktop host (fast IsWindow every tick; deep Progman check every 2s or on layout change).
        let monitors_changed = monitors != self.last_monitors.as_slice();
        let deep_check = monitors_changed || self.last_host_check.elapsed() >= HOST_VERIFY_INTERVAL;
        let host_ok = match self.host {
            Some(host) => unsafe {
                let alive = IsWindow(Some(host.parent)).as_bool()
                    && IsWindow(Some(host.def_view)).as_bool();
                if !alive {
                    false
                } else if deep_check {
                    self.last_host_check = Instant::now();
                    GetParent(host.def_view).ok() == Some(host.def_view_parent)
                        && FindWindowW(w!("Progman"), None).ok() == Some(host.progman)
                } else {
                    true
                }
            },
            None => false,
        };

        let mut host_changed = false;
        if !host_ok {
            if self.host.take().is_some() {
                self.renderers.clear();
                self.failures.clear();
                self.host_retry.reset();
            }
            if self.host_retry.ready(Instant::now()) {
                self.host = self.find_host();
                if self.host.is_some() {
                    self.host_retry.reset();
                    self.last_host_check = Instant::now();
                    host_changed = true;
                } else {
                    self.host_retry.failed(Instant::now());
                }
            }
        }

        let Some(host) = self.host else {
            for (id, assignment) in assignments {
                if assignment.video_path.as_deref().is_some_and(|path| !is_photo(path)) {
                    errors.insert(
                        id.clone(),
                        "Waiting for the Windows desktop to start.".to_string(),
                    );
                }
            }
            return errors;
        };

        // Drop renderers whose display vanished or whose wallpaper was cleared or switched to a photo.
        self.renderers.retain(|id, _| {
            monitors.iter().any(|monitor| &monitor.id == id)
                && assignments
                    .get(id)
                    .and_then(|assignment| assignment.video_path.as_deref())
                    .is_some_and(|path| !is_photo(path))
        });
        // Forget failures once the assignment or display changes.
        self.failures.retain(|id, failure| {
            monitors.iter().any(|monitor| &monitor.id == id)
                && assignments.get(id).is_some_and(|assignment| {
                    assignment.video_path.as_deref() == Some(failure.path.as_str())
                        && assignment.fit == failure.fit
                })
        });

        let check_placement = monitors_changed || host_changed;

        for monitor in monitors {
            // A fullscreen app holds only the display it covers.
            let playing = playing && covered != Some(monitor.id.as_str());
            let Some(assignment) = assignments.get(&monitor.id) else {
                continue;
            };
            let Some(path) = assignment.video_path.as_deref().filter(|p| !is_photo(p)) else {
                continue;
            };

            let rebuild = match self.renderers.get(&monitor.id) {
                Some(renderer) => {
                    renderer.path != path
                        || renderer.fit != assignment.fit
                        || unsafe {
                            !IsWindow(Some(renderer.clip)).as_bool()
                                || !IsWindow(Some(renderer.video)).as_bool()
                                || GetParent(renderer.clip).ok() != Some(host.parent)
                        }
                }
                None => true,
            };
            if rebuild {
                self.renderers.remove(&monitor.id);
                if let Some(failure) = self.failures.get(&monitor.id) {
                    if !failure.retry.ready(Instant::now()) {
                        errors.insert(monitor.id.clone(), failure.message.clone());
                        continue;
                    }
                }
                match self.create_renderer(host, monitor, path, assignment.fit, playing) {
                    Ok(renderer) => {
                        self.renderers.insert(monitor.id.clone(), renderer);
                    }
                    Err(message) => {
                        self.remember_failure(&monitor.id, path, assignment.fit, message.clone());
                        errors.insert(monitor.id.clone(), message);
                        continue;
                    }
                }
            }

            let Some(renderer) = self.renderers.get_mut(&monitor.id) else {
                continue;
            };

            if renderer.playing != playing {
                let switched = unsafe {
                    if playing {
                        renderer.engine.Play()
                    } else {
                        renderer.engine.Pause()
                    }
                };
                match switched {
                    Ok(()) => renderer.playing = playing,
                    Err(err) => {
                        let action = if playing { "resume" } else { "pause" };
                        let message = format!("Playback couldn't {action}: {err}");
                        if let Ok(mut slot) = renderer.error.lock() {
                            *slot = Some(message);
                        }
                    }
                }
            }

            // Recompute parent coordinates only when monitors or host actually changed.
            if check_placement && !rebuild {
                match unsafe { monitor_placement(host, monitor) } {
                    Ok(rect) if renderer.rect != rect => {
                        let (x, y, width, height) = rect;
                        let moved = unsafe {
                            SetWindowPos(
                                renderer.clip,
                                host.insert_after,
                                x,
                                y,
                                width,
                                height,
                                SWP_NOACTIVATE,
                            )
                        };
                        if let Err(err) = moved {
                            errors.insert(
                                monitor.id.clone(),
                                format!("Couldn't fit the wallpaper to this display: {err}"),
                            );
                            continue;
                        }
                        renderer.rect = rect;
                        renderer.layout = None;
                    }
                    Ok(_) => {}
                    Err(message) => {
                        errors.insert(monitor.id.clone(), message);
                        continue;
                    }
                }
            }

            if renderer.layout.is_none() {
                unsafe { size_video_to_monitor(renderer, assignment.fit) };
            }

            // A decoder can report a delayed error after construction (for example
            // if a disk was not ready at login). Rebuild with the same cooldown.
            let failure = renderer.error.lock().ok().and_then(|slot| slot.clone());
            let healthy = renderer.created_at.elapsed() >= Duration::from_secs(30);
            if let Some(message) = failure {
                self.renderers.remove(&monitor.id);
                self.remember_failure(&monitor.id, path, assignment.fit, message.clone());
                errors.insert(monitor.id.clone(), message);
            } else if healthy {
                self.failures.remove(&monitor.id);
            }
        }

        if monitors_changed {
            self.last_monitors = monitors.to_vec();
        }

        errors
    }

    fn pump(&mut self, wait: Duration) {
        unsafe {
            let mut message: MSG = std::mem::zeroed();
            while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
        std::thread::sleep(wait);
    }

    fn shutdown(&mut self) {
        self.release_video_engine();
        self.last_monitors.clear();
        unsafe {
            if let Some(instance) = self.instance.take() {
                if self.class_registered {
                    let _ = UnregisterClassW(CLASS_NAME, Some(instance));
                }
            }
            if let Some(brush) = self.brush.take() {
                let _ = DeleteObject(HGDIOBJ(brush.0));
            }
            if self.com_initialized {
                CoUninitialize();
            }
        }
        self.class_registered = false;
        self.com_initialized = false;
    }
}

impl Drop for Platform {
    fn drop(&mut self) {
        self.shutdown();
    }
}

impl Platform {
    fn ensure_com(&mut self) -> Result<(), String> {
        if self.com_initialized {
            return Ok(());
        }
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED)
                .ok()
                .map_err(|err| format!("Couldn't initialize COM: {err}"))?;
        }
        self.com_initialized = true;
        Ok(())
    }

    /// Tear down D3D11, Media Foundation, and desktop renderers when no monitor
    /// needs video playback (or after a GPU device reset).
    fn release_video_engine(&mut self) {
        self.renderers.clear();
        self.failures.clear();
        self.host = None;
        self.host_retry.reset();
        self.factory = None;
        self.manager = None;
        self.device = None;
        if self.mf_started {
            unsafe {
                let _ = MFShutdown();
            }
            self.mf_started = false;
        }
        self.started = false;
        self.init_error = None;
        self.init_retry.reset();
    }

    fn retry_initialize(&mut self) {
        if self.started || !self.init_retry.ready(Instant::now()) {
            return;
        }
        match self.initialize() {
            Ok(()) => {
                self.started = true;
                self.init_error = None;
                self.init_retry.reset();
            }
            Err(message) => {
                self.init_error = Some(message);
                self.init_retry.failed(Instant::now());
            }
        }
    }

    /// Each successful native initialization stage is retained on this thread.
    /// Retrying a graphics failure must not initialize COM or MF a second time.
    fn initialize(&mut self) -> Result<(), String> {
        unsafe {
            if self.instance.is_none() {
                let module = GetModuleHandleW(None)
                    .map_err(|err| format!("Couldn't access the program module: {err}"))?;
                self.instance = Some(HINSTANCE(module.0));
            }
            if !self.class_registered {
                let instance = self.instance.ok_or("The program module is unavailable.")?;
                self.register_class(instance)?;
            }
            self.ensure_com()?;
            if !self.mf_started {
                MFStartup(MF_VERSION, MFSTARTUP_FULL)
                    .map_err(|err| format!("Couldn't start Media Foundation: {err}"))?;
                self.mf_started = true;
            }
        }

        let (factory, manager, device) = init_graphics()
            .map_err(|err| format!("Couldn't create the hardware video device: {err}"))?;
        self.factory = Some(factory);
        self.manager = Some(manager);
        self.device = Some(device);
        Ok(())
    }

    fn remember_failure(&mut self, id: &str, path: &str, fit: FitMode, message: String) {
        let failure = self.failures.entry(id.to_string()).or_insert_with(|| RendererFailure {
            path: path.to_string(),
            fit,
            message: String::new(),
            retry: RetryBackoff::default(),
        });
        failure.message = message;
        failure.retry.failed(Instant::now());
    }

    fn register_class(&mut self, instance: HINSTANCE) -> Result<(), String> {
        let brush = unsafe { CreateSolidBrush(COLORREF(0)) };
        let cursor = unsafe { LoadCursorW(None, IDC_ARROW) }
            .unwrap_or(HCURSOR(std::ptr::null_mut()));
        let class = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: WNDCLASS_STYLES(0),
            lpfnWndProc: Some(window_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: instance,
            hIcon: HICON(std::ptr::null_mut()),
            hCursor: cursor,
            hbrBackground: brush,
            lpszMenuName: PCWSTR::null(),
            lpszClassName: CLASS_NAME,
            hIconSm: HICON(std::ptr::null_mut()),
        };
        if unsafe { RegisterClassExW(&class) } == 0 {
            let err = windows::core::Error::from_win32();
            unsafe {
                let _ = DeleteObject(HGDIOBJ(brush.0));
            }
            return Err(format!("RegisterClassExW failed: {err}"));
        }
        self.brush = Some(brush);
        self.class_registered = true;
        Ok(())
    }

    fn find_host(&self) -> Option<DesktopHost> {
        unsafe {
            let progman = FindWindowW(w!("Progman"), None).ok()?;
            let raised =
                (GetWindowLongW(progman, GWL_EXSTYLE) as u32 & WS_EX_NOREDIRECTIONBITMAP.0) != 0;

            // Ask Explorer to ensure the wallpaper WorkerW exists.
            let _ = SendMessageTimeoutW(
                progman,
                WM_SPAWN_WORKER,
                WPARAM(0xD),
                LPARAM(0x1),
                SMTO_NORMAL,
                1000,
                None,
            );

            let mut search = HostSearch {
                host: None,
                def_view: None,
            };
            let _ = EnumWindows(
                Some(find_def_view),
                LPARAM(&mut search as *mut HostSearch as isize),
            );
            let (host_top, def_view) = match (search.host, search.def_view) {
                (Some(host), Some(view)) => (host, view),
                _ => {
                    let view = FindWindowExW(Some(progman), None, w!("SHELLDLL_DefView"), None)
                        .ok()?;
                    (progman, view)
                }
            };

            // Do not attach to a raised desktop before DefView is a Progman child.
            let def_view_parent = GetParent(def_view).ok()?;
            if raised && def_view_parent != progman {
                return None;
            }
            let (parent, insert_after) = if raised {
                (progman, Some(def_view))
            } else {
                match FindWindowExW(None, Some(host_top), w!("WorkerW"), None) {
                    Ok(worker_w) => (worker_w, None),
                    Err(_) => (host_top, Some(def_view)),
                }
            };

            Some(DesktopHost {
                progman,
                parent,
                def_view,
                def_view_parent,
                raised,
                insert_after,
            })
        }
    }

    fn create_renderer(
        &self,
        host: DesktopHost,
        monitor: &Monitor,
        path: &str,
        fit: FitMode,
        playing: bool,
    ) -> Result<Renderer, String> {
        let instance = self
            .instance
            .ok_or_else(|| "The wallpaper window class is unavailable.".to_string())?;
        let factory = self
            .factory
            .as_ref()
            .ok_or_else(|| "The video engine is unavailable.".to_string())?;
        let manager = self
            .manager
            .as_ref()
            .ok_or_else(|| "The video device is unavailable.".to_string())?;

        unsafe {
            let mut ex_style = WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
            if host.raised {
                ex_style |= WS_EX_LAYERED;
            }

            let clip = CreateWindowExW(
                ex_style,
                CLASS_NAME,
                PCWSTR::null(),
                WS_POPUP | WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
                0,
                0,
                1,
                1,
                None,
                None,
                Some(instance),
                None,
            )
            .map_err(|err| format!("Couldn't create the wallpaper surface: {err}"))?;

            let created = (|| -> Result<Renderer, String> {
                if host.raised {
                    SetLayeredWindowAttributes(clip, COLORREF(0), 255, LWA_ALPHA).map_err(
                        |err| format!("Couldn't make the wallpaper surface transparent: {err}"),
                    )?;
                }
                attach_to_desktop(clip, host)?;

                let (x, y, width, height) = monitor_placement(host, monitor)?;
                SetWindowPos(
                    clip,
                    host.insert_after,
                    x,
                    y,
                    width,
                    height,
                    SWP_NOACTIVATE,
                )
                .map_err(|err| format!("Couldn't position the wallpaper surface: {err}"))?;

                let video = CreateWindowExW(
                    WINDOW_EX_STYLE(0),
                    CLASS_NAME,
                    PCWSTR::null(),
                    WS_CHILD | WS_VISIBLE,
                    0,
                    0,
                    width,
                    height,
                    Some(clip),
                    None,
                    Some(instance),
                    None,
                )
                .map_err(|err| format!("Couldn't create the video surface: {err}"))?;

                let error: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
                let notify: IMFMediaEngineNotify = Notify {
                    error: error.clone(),
                }
                .into();

                let built = (|| -> windows::core::Result<IMFMediaEngine> {
                    let mut attributes: Option<IMFAttributes> = None;
                    MFCreateAttributes(&mut attributes, 4)?;
                    let attributes = attributes
                        .as_ref()
                        .ok_or_else(|| windows::core::Error::from_hresult(E_FAIL))?;
                    attributes.SetUnknown(&MF_MEDIA_ENGINE_CALLBACK, &notify)?;
                    attributes.SetUnknown(&MF_MEDIA_ENGINE_DXGI_MANAGER, manager)?;
                    attributes.SetUINT64(&MF_MEDIA_ENGINE_PLAYBACK_HWND, video.0 as u64)?;

                    let engine: IMFMediaEngine = factory.CreateInstance(
                        MF_MEDIA_ENGINE_FORCEMUTE.0 as u32,
                        attributes,
                    )?;
                    engine.SetLoop(true)?;
                    engine.SetMuted(true)?;
                    let url = file_url(path)?;
                    engine.SetSource(&BSTR::from(url))?;
                    if playing {
                        engine.Play()?;
                    } else {
                        engine.Pause()?;
                    }
                    Ok(engine)
                })();

                let engine = built.map_err(|err| format!("Couldn't open this video: {err}"))?;
                let _ = ShowWindow(clip, SW_SHOWNOACTIVATE);

                Ok(Renderer {
                    clip,
                    video,
                    engine,
                    _notify: notify,
                    error,
                    path: path.to_string(),
                    fit,
                    playing,
                    created_at: Instant::now(),
                    layout: None,
                    rect: (x, y, width, height),
                })
            })();

            if created.is_err() {
                let _ = DestroyWindow(clip);
            }
            created
        }
    }
}

/// Convert a monitor's screen rect into parent-client coordinates.
unsafe fn monitor_placement(
    host: DesktopHost,
    monitor: &Monitor,
) -> Result<(i32, i32, i32, i32), String> {
    let mut points = [
        POINT {
            x: monitor.x,
            y: monitor.y,
        },
        POINT {
            x: monitor.x + monitor.width,
            y: monitor.y + monitor.height,
        },
    ];
    MapWindowPoints(None, Some(host.parent), &mut points);
    Ok((
        points[0].x,
        points[0].y,
        (points[1].x - points[0].x).max(1),
        (points[1].y - points[0].y).max(1),
    ))
}

/// MediaEngine takes a URL, not a bare filesystem path.
unsafe fn file_url(path: &str) -> windows::core::Result<String> {
    let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
    let mut buffer = vec![0u16; wide.len().saturating_mul(3).max(64)];
    let mut length = buffer.len() as u32;
    UrlCreateFromPathW(
        PCWSTR(wide.as_ptr()),
        PWSTR(buffer.as_mut_ptr()),
        &mut length,
        0,
    )?;
    let written = &buffer[..(length as usize).min(buffer.len())];
    let end = written.iter().position(|&unit| unit == 0).unwrap_or(written.len());
    Ok(String::from_utf16_lossy(&written[..end]))
}

/// Re-parent the top-level popup into the desktop host as a clipped child.
unsafe fn attach_to_desktop(clip: HWND, host: DesktopHost) -> Result<(), String> {
    use windows::Win32::UI::WindowsAndMessaging::{
        GetParent, GetWindowLongPtrW, SetParent, SetWindowLongPtrW, SWP_FRAMECHANGED,
        SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
    };

    let style = GetWindowLongPtrW(clip, GWL_STYLE) as u32;
    let child_style = (style & !WS_POPUP.0) | (WS_CHILD | WS_CLIPCHILDREN | WS_CLIPSIBLINGS).0;
    SetWindowLongPtrW(clip, GWL_STYLE, child_style as isize);
    let _ = SetParent(clip, Some(host.parent));
    if GetParent(clip).ok() != Some(host.parent) {
        return Err("Couldn't attach the wallpaper to the desktop.".to_string());
    }
    let _ = SetWindowPos(
        clip,
        None,
        0,
        0,
        0,
        0,
        SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED,
    );
    Ok(())
}

/// Size the video surface so its aspect ratio matches the source. `contain`
/// letterboxes inside the clip window; `cover` overflows it and is cropped.
unsafe fn size_video_to_monitor(renderer: &mut Renderer, fit: FitMode) {
    let mut video_width = 0u32;
    let mut video_height = 0u32;
    if renderer
        .engine
        .GetNativeVideoSize(Some(&mut video_width), Some(&mut video_height))
        .is_ok()
        && video_width > 0
        && video_height > 0
    {
        let clip_w = renderer.rect.2.max(1);
        let clip_h = renderer.rect.3.max(1);
        let scale_x = clip_w as f64 / video_width as f64;
        let scale_y = clip_h as f64 / video_height as f64;
        let scale = if fit == FitMode::Cover {
            scale_x.max(scale_y)
        } else {
            scale_x.min(scale_y)
        };
        let width = ((video_width as f64 * scale).round() as i32).max(1);
        let height = ((video_height as f64 * scale).round() as i32).max(1);
        let x = (clip_w - width) / 2;
        let y = (clip_h - height) / 2;
        let _ = MoveWindow(renderer.video, x, y, width, height, true);
        renderer.layout = Some((video_width, video_height));
    }
}
