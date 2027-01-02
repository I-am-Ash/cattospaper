use crate::model::{Assignment, EngineStatus, FitMode, Monitor, PetMode, Snapshot, VERSION};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::mpsc::{self, SyncSender};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "windows")]
use windows::Platform;

#[cfg(not(target_os = "windows"))]
mod stub;
#[cfg(not(target_os = "windows"))]
use stub::Platform;

const TICK: Duration = Duration::from_millis(250);
const MONITOR_REFRESH: Duration = Duration::from_millis(2000);
const MEMORY_REFRESH: Duration = Duration::from_millis(1000);
/// Retry temporary startup/device failures without hammering Explorer or a decoder.
#[cfg(any(target_os = "windows", test))]
#[derive(Clone, Debug)]
struct RetryBackoff {
    next: Option<Instant>,
    delay: Duration,
}

#[cfg(any(target_os = "windows", test))]
impl Default for RetryBackoff {
    fn default() -> Self {
        Self { next: None, delay: Duration::from_secs(1) }
    }
}

#[cfg(any(target_os = "windows", test))]
impl RetryBackoff {
    fn ready(&self, now: Instant) -> bool {
        self.next.map_or(true, |next| now >= next)
    }

    fn failed(&mut self, now: Instant) {
        self.next = Some(now + self.delay);
        self.delay = (self.delay * 2).min(Duration::from_secs(30));
    }

    fn reset(&mut self) {
        *self = Self::default();
    }
}

const VIDEO_EXTENSIONS: [&str; 11] = [
    "mp4", "m4v", "mov", "wmv", "avi", "mkv", "webm", "jpg", "jpeg", "png", "bmp",
];

/// Platform-specific renderer. One instance lives on the engine thread.
trait EnginePlatform {
    fn new() -> Self;
    fn running(&self) -> bool;
    fn monitors(&mut self) -> Vec<Monitor>;
    /// Id of the display covered by a fullscreen foreground app, if any.
    fn fullscreen(&self, monitors: &[Monitor]) -> Option<String>;
    /// Reconcile live renderers with the desired state and return per-monitor errors.
    fn apply(
        &mut self,
        monitors: &[Monitor],
        assignments: &HashMap<String, Assignment>,
        playing: bool,
        covered: Option<&str>,
    ) -> HashMap<String, String>;
    fn pump(&mut self, wait: Duration);
    fn shutdown(&mut self);
}

pub fn is_supported_video(path: &str) -> bool {
    Path::new(path)
        .extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.to_ascii_lowercase())
        .is_some_and(|ext| VIDEO_EXTENSIONS.contains(&ext.as_str()))
}

struct Inner {
    monitors: Vec<Monitor>,
    assignments: HashMap<String, Assignment>,
    paused: bool,
    startup_enabled: bool,
    pet_mode: PetMode,
    engine: EngineStatus,
    shutdown: bool,
    last_emitted: Option<Snapshot>,
    detect_requested: u64,
    detect_completed: u64,
}

pub struct Poll {
    assignments: HashMap<String, Assignment>,
    paused: bool,
    shutdown: bool,
    detect_requested: u64,
    detect_completed: u64,
}

/// State shared between the Tauri commands, the tray and the engine thread.
pub struct Shared {
    inner: Mutex<Inner>,
    app: OnceLock<AppHandle>,
}

impl Shared {
    pub fn new(assignments: HashMap<String, Assignment>, pet_mode: PetMode) -> Self {
        Self {
            inner: Mutex::new(Inner {
                monitors: Vec::new(),
                assignments,
                paused: false,
                startup_enabled: false,
                pet_mode,
                engine: EngineStatus {
                    running: false,
                    auto_paused_display: None,
                    working_set_mb: None,
                    errors: HashMap::new(),
                },
                shutdown: false,
                last_emitted: None,
                detect_requested: 0,
                detect_completed: 0,
            }),
            app: OnceLock::new(),
        }
    }

    pub fn attach(&self, app: AppHandle) {
        let _ = self.app.set(app);
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn build(inner: &Inner) -> Snapshot {
        let connected: HashSet<&str> = inner.monitors.iter().map(|m| m.id.as_str()).collect();
        let assignments = inner
            .assignments
            .iter()
            .filter(|(id, a)| connected.contains(id.as_str()) && a.video_path.is_some())
            .map(|(id, a)| (id.clone(), a.clone()))
            .collect();
        Snapshot {
            monitors: inner.monitors.clone(),
            assignments,
            paused: inner.paused,
            startup_enabled: inner.startup_enabled,
            pet_mode: inner.pet_mode,
            engine: inner.engine.clone(),
            version: VERSION.to_string(),
        }
    }

    pub fn snapshot(&self) -> Snapshot {
        Self::build(&self.lock())
    }

    /// Emit a `snapshot` event if anything visible changed.
    fn commit(&self) {
        let next = {
            let mut inner = self.lock();
            let next = Self::build(&inner);
            if inner.last_emitted.as_ref() == Some(&next) {
                return;
            }
            inner.last_emitted = Some(next.clone());
            next
        };
        if let Some(app) = self.app.get() {
            let _ = app.emit("snapshot", next);
        }
    }

    pub fn persisted_assignments(&self) -> HashMap<String, Assignment> {
        self.lock()
            .assignments
            .iter()
            .filter(|(_, a)| a.video_path.is_some())
            .map(|(id, a)| (id.clone(), a.clone()))
            .collect()
    }

    pub fn pet_mode(&self) -> PetMode {
        self.lock().pet_mode
    }

    pub fn set_pet_mode(&self, mode: PetMode) -> Snapshot {
        self.lock().pet_mode = mode;
        self.commit();
        self.snapshot()
    }

    #[cfg(target_os = "windows")]
    pub fn is_fullscreen_active(&self) -> bool {
        self.lock().engine.auto_paused_display.is_some()
    }

    #[cfg(target_os = "windows")]
    pub fn is_shutdown(&self) -> bool {
        self.lock().shutdown
    }

    fn ensure_monitor(inner: &Inner, monitor_id: &str) -> Result<(), String> {
        if inner.monitors.iter().any(|m| m.id == monitor_id) {
            Ok(())
        } else {
            Err("That display is no longer connected.".to_string())
        }
    }

    pub fn assign_video(&self, monitor_id: &str, video_path: &str) -> Result<Snapshot, String> {
        validate_video_path(video_path)?;
        {
            let mut inner = self.lock();
            Self::ensure_monitor(&inner, monitor_id)?;
            let fit = inner
                .assignments
                .get(monitor_id)
                .map(|a| a.fit)
                .unwrap_or(FitMode::Cover);
            inner.assignments.insert(
                monitor_id.to_string(),
                Assignment {
                    video_path: Some(video_path.to_string()),
                    fit,
                },
            );
        }
        self.commit();
        Ok(self.snapshot())
    }

    pub fn clear_video(&self, monitor_id: &str) -> Result<Snapshot, String> {
        {
            let mut inner = self.lock();
            Self::ensure_monitor(&inner, monitor_id)?;
            inner.assignments.remove(monitor_id);
        }
        self.commit();
        Ok(self.snapshot())
    }

    pub fn set_fit(&self, monitor_id: &str, fit: FitMode) -> Result<Snapshot, String> {
        {
            let mut inner = self.lock();
            Self::ensure_monitor(&inner, monitor_id)?;
            let Some(assignment) = inner.assignments.get_mut(monitor_id) else {
                return Err("Choose a video for this display before changing how it fits.".into());
            };
            if assignment.video_path.is_none() {
                return Err("Choose a video for this display before changing how it fits.".into());
            }
            assignment.fit = fit;
        }
        self.commit();
        Ok(self.snapshot())
    }

    pub fn set_paused(&self, paused: bool) -> Snapshot {
        self.lock().paused = paused;
        self.commit();
        self.snapshot()
    }

    pub fn set_startup_enabled(&self, enabled: bool) -> Snapshot {
        self.lock().startup_enabled = enabled;
        self.commit();
        self.snapshot()
    }

    pub fn toggle_paused(&self) -> bool {
        let paused = {
            let mut inner = self.lock();
            inner.paused = !inner.paused;
            inner.paused
        };
        self.commit();
        paused
    }

    pub fn request_shutdown(&self) {
        self.lock().shutdown = true;
    }

    /// Ask the engine thread to re-enumerate displays now and wait briefly for
    /// its fresh snapshot.
    pub fn detect_displays(&self) -> Snapshot {
        let target = {
            let mut inner = self.lock();
            inner.detect_requested += 1;
            inner.detect_requested
        };
        let deadline = Instant::now() + Duration::from_millis(1500);
        while Instant::now() < deadline {
            if self.lock().detect_completed >= target {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        self.snapshot()
    }

    fn complete_detect(&self, target: u64) {
        let mut inner = self.lock();
        if target > inner.detect_completed {
            inner.detect_completed = target;
        }
    }

    fn poll(&self) -> Poll {
        let inner = self.lock();
        Poll {
            assignments: inner.assignments.clone(),
            paused: inner.paused,
            shutdown: inner.shutdown,
            detect_requested: inner.detect_requested,
            detect_completed: inner.detect_completed,
        }
    }

    fn publish(
        &self,
        monitors: Vec<Monitor>,
        running: bool,
        auto_paused_display: Option<String>,
        errors: HashMap<String, String>,
        working_set_mb: Option<f64>,
    ) {
        {
            let mut inner = self.lock();
            inner.monitors = monitors;
            inner.engine = EngineStatus {
                running,
                auto_paused_display,
                working_set_mb,
                errors,
            };
        }
        self.commit();
    }

    fn mark_stopped(&self) {
        self.lock().engine.running = false;
        self.commit();
    }
}

fn validate_video_path(path: &str) -> Result<(), String> {
    if path.trim().is_empty() {
        return Err("Choose a video file first.".into());
    }
    if !is_supported_video(path) {
        return Err(
            "Unsupported file type. Choose a video (MP4, MOV, MKV, WebM, WMV, AVI) or a photo (JPG, PNG, BMP).".into(),
        );
    }
    let meta = std::fs::metadata(path).map_err(|_| {
        "That video file can't be found. It may have been moved or deleted.".to_string()
    })?;
    if !meta.is_file() {
        return Err("Choose a video file, not a folder.".into());
    }
    Ok(())
}

pub struct EngineHandle {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

impl EngineHandle {
    pub fn start(shared: Arc<Shared>) -> Self {
        let (ready_tx, ready_rx) = mpsc::sync_channel::<()>(1);
        let thread_shared = shared.clone();
        let thread = thread::Builder::new()
            .name("cattos-paper-engine".into())
            .spawn(move || engine_main(thread_shared, ready_tx))
            .expect("failed to spawn the Cattos Paper engine thread");
        // Wait for the first snapshot so the UI opens with the display list.
        let _ = ready_rx.recv_timeout(Duration::from_secs(5));
        Self {
            shared,
            thread: Some(thread),
        }
    }

    pub fn shutdown(&mut self) {
        self.shared.request_shutdown();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for EngineHandle {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn engine_main(shared: Arc<Shared>, ready: SyncSender<()>) {
    let mut platform = Platform::new();
    let mut ready = Some(ready);
    let mut monitors: Vec<Monitor> = Vec::new();
    let mut since_monitors = Instant::now() - MONITOR_REFRESH;
    let mut since_memory = Instant::now() - MEMORY_REFRESH;
    let mut memory_mb: Option<f64> = None;
    let mut last_diagnostic = None;
    let launch_time = Instant::now();

    loop {
        let poll = shared.poll();
        if poll.shutdown {
            break;
        }

        let detect_target = (poll.detect_requested > poll.detect_completed)
            .then_some(poll.detect_requested);
        if detect_target.is_some() || since_monitors.elapsed() >= MONITOR_REFRESH {
            let detected = platform.monitors();
            if detected != monitors {
                monitors = detected;
            }
            since_monitors = Instant::now();
        }

        let covered = platform.fullscreen(&monitors);
        let playing = !poll.paused;
        let active: HashMap<String, Assignment> = monitors
            .iter()
            .filter_map(|monitor| {
                poll.assignments
                    .get(&monitor.id)
                    .filter(|assignment| assignment.video_path.is_some())
                    .map(|assignment| (monitor.id.clone(), assignment.clone()))
            })
            .collect();
        let errors = platform.apply(&monitors, &active, playing, covered.as_deref());

        if since_memory.elapsed() >= MEMORY_REFRESH {
            memory_mb = process_memory_mb();
            since_memory = Instant::now();
        }

        // Log only meaningful transitions, not every engine tick. Keep wallpaper paths
        // and monitor identifiers out of the diagnostic summary.
        let mut messages: Vec<String> = errors.values().cloned().collect();
        messages.sort();
        messages.dedup();
        let diagnostic = (platform.running(), monitors.len(), active.len(), poll.assignments.len(), messages);
        if last_diagnostic.as_ref() != Some(&diagnostic) {
            if let Some(app) = shared.app.get() {
                crate::settings::append_startup_log(app, &format!(
                    "[{}s] Engine ready: {}; displays: {}; connected assignments: {}/{}; errors: {:?}",
                    launch_time.elapsed().as_secs(), diagnostic.0, diagnostic.1,
                    diagnostic.2, diagnostic.3, diagnostic.4
                ));
            }
            last_diagnostic = Some(diagnostic);
        }

        shared.publish(
            monitors.clone(),
            platform.running(),
            covered,
            errors,
            memory_mb,
        );
        if let Some(target) = detect_target {
            shared.complete_detect(target);
        }
        if let Some(tx) = ready.take() {
            let _ = tx.send(());
        }

        platform.pump(TICK);
    }

    platform.shutdown();
    shared.mark_stopped();
}

#[cfg(target_os = "windows")]
fn process_memory_mb() -> Option<f64> {
    use ::windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
    use ::windows::Win32::System::Threading::GetCurrentProcess;

    unsafe {
        let mut counters: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
        counters.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        GetProcessMemoryInfo(GetCurrentProcess(), &mut counters, counters.cb).ok()?;
        Some(counters.WorkingSetSize as f64 / (1024.0 * 1024.0))
    }
}

#[cfg(not(target_os = "windows"))]
fn process_memory_mb() -> Option<f64> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transient_failures_back_off_and_recover() {
        let start = Instant::now();
        let mut retry = RetryBackoff::default();
        assert!(retry.ready(start));
        retry.failed(start);
        assert!(!retry.ready(start + Duration::from_millis(999)));
        assert!(retry.ready(start + Duration::from_secs(1)));
        let second = start + Duration::from_secs(1);
        retry.failed(second);
        assert!(!retry.ready(second + Duration::from_secs(1)));
        assert!(retry.ready(second + Duration::from_secs(2)));
        for _ in 0..16 {
            retry.failed(second);
        }
        assert!(!retry.ready(second + Duration::from_secs(29)));
        assert!(retry.ready(second + Duration::from_secs(30)));
        retry.reset();
        assert!(retry.ready(second));
    }

    #[test]
    fn supported_video_extensions_are_case_insensitive() {
        assert!(is_supported_video("C:\\clips\\Loop.MP4"));
        assert!(is_supported_video("/home/me/loop.webm"));
        assert!(!is_supported_video("C:\\clips\\notes.txt"));
        assert!(!is_supported_video("C:\\clips\\noextension"));
    }

    #[test]
    fn video_validation_rejects_bad_paths() {
        assert!(validate_video_path("").is_err());
        assert!(validate_video_path("C:\\clips\\missing.mp4").is_err());
        assert!(validate_video_path("C:\\clips\\file.txt").is_err());
    }

    #[test]
    fn commands_keep_assignments_consistent() {
        let shared = Shared::new(HashMap::new(), PetMode::Off);
        shared.publish(
            vec![MockMonitor::monitor("display1")],
            true,
            None,
            HashMap::new(),
            None,
        );

        assert!(shared.assign_video("missing", "C:\\x.mp4").is_err());
        assert!(shared.set_fit("display1", FitMode::Contain).is_err());
        assert!(shared.clear_video("missing").is_err());

        // A real temporary file passes validation.
        let path = std::env::temp_dir().join(format!("cattos-paper-test-{}.mp4", std::process::id()));
        std::fs::write(&path, b"not really a video").unwrap();
        let path_str = path.to_string_lossy().to_string();

        let snapshot = shared
            .assign_video("display1", &path_str)
            .expect("assign");
        assert_eq!(snapshot.assignments["display1"].fit, FitMode::Cover);
        let snapshot = shared.set_fit("display1", FitMode::Contain).expect("fit");
        assert_eq!(snapshot.assignments["display1"].fit, FitMode::Contain);

        // Pausing and pet mode are user state and survive assignment edits.
        shared.set_paused(true);
        assert_eq!(shared.set_pet_mode(PetMode::Cat).pet_mode, PetMode::Cat);
        assert!(shared.set_startup_enabled(true).startup_enabled);
        let snapshot = shared.clear_video("display1").expect("clear");
        assert!(snapshot.assignments.is_empty());
        assert!(snapshot.paused);
        assert_eq!(snapshot.pet_mode, PetMode::Cat);
        assert!(snapshot.startup_enabled);

        let _ = std::fs::remove_file(path);
    }

    struct MockMonitor;
    impl MockMonitor {
        fn monitor(id: &str) -> Monitor {
            Monitor {
                id: id.into(),
                name: "Test Display".into(),
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
                is_primary: true,
            }
        }
    }
}
