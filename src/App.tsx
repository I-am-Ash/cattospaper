import { useCallback, useEffect, useState } from "react";
import type { Backend } from "./lib/backend";
import { defaultSelection } from "./lib/backend";
import { createBackend } from "./lib/createBackend";
import { errorMessage } from "./lib/format";
import type { FitMode, PetMode, Snapshot } from "./types";
import { DisplayMap } from "./components/DisplayMap";
import { MonitorInspector } from "./components/MonitorInspector";
import { Sidebar } from "./components/Sidebar";
import {
  AlertIcon,
  CloseIcon,
  CatMark,
  FlaskIcon,
  PauseIcon,
} from "./components/Icons";

interface AppProps {
  /** Injectable for tests and Storybook-like previews. Defaults to mock or Tauri. */
  backend?: Backend;
}

export default function App({ backend: providedBackend }: AppProps) {
  const [backend] = useState<Backend>(() => providedBackend ?? createBackend());
  const [snapshot, setSnapshot] = useState<Snapshot | null>(null);
  const [selectedId, setSelectedId] = useState<string | undefined>(undefined);
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const keepSelectionValid = useCallback((next: Snapshot, previous: string | undefined) => {
    return previous && next.monitors.some((monitor) => monitor.id === previous)
      ? previous
      : defaultSelection(next);
  }, []);

  const refresh = useCallback(async () => {
    setLoading(true);
    setLoadError(null);
    try {
      const next = await backend.getSnapshot();
      setSnapshot(next);
      setSelectedId((previous) => keepSelectionValid(next, previous));
    } catch (error) {
      setLoadError(errorMessage(error));
    } finally {
      setLoading(false);
    }
  }, [backend, keepSelectionValid]);

  useEffect(() => {
    let alive = true;
    setLoading(true);
    setLoadError(null);

    backend
      .getSnapshot()
      .then((next) => {
        if (!alive) return;
        setSnapshot(next);
        setSelectedId((previous) => keepSelectionValid(next, previous));
        setLoading(false);
      })
      .catch((error: unknown) => {
        if (!alive) return;
        setLoadError(errorMessage(error));
        setLoading(false);
      });

    const unsubscribe = backend.subscribe((next) => {
      if (!alive) return;
      setSnapshot(next);
      setSelectedId((previous) => keepSelectionValid(next, previous));
    });

    return () => {
      alive = false;
      unsubscribe();
    };
  }, [backend, keepSelectionValid]);

  const runAction = useCallback(
    async (action: () => Promise<Snapshot>) => {
      setBusy(true);
      try {
        const next = await action();
        setSnapshot(next);
        setSelectedId((previous) => keepSelectionValid(next, previous));
        setActionError(null);
      } catch (error) {
        setActionError(errorMessage(error));
      } finally {
        setBusy(false);
      }
    },
    [keepSelectionValid],
  );

  if (!snapshot) {
    return (
      <div className="splash">
        <div className="splash-card">
          <CatMark className="splash-mark" />
          {loading && !loadError ? (
            <>
              <h1>Waking the engine</h1>
              <p>Checking your displays and loading saved wallpapers.</p>
              <span className="splash-progress" aria-hidden="true" />
            </>
          ) : (
            <>
              <span className="splash-error-icon" aria-hidden="true">
                <AlertIcon />
              </span>
              <h1>Couldn’t reach the engine</h1>
              <p>{loadError ?? "The backend did not return a snapshot."}</p>
              <button type="button" className="button primary" onClick={() => void refresh()}>
                Try again
              </button>
            </>
          )}
        </div>
      </div>
    );
  }

  const selectedMonitor =
    snapshot.monitors.find((monitor) => monitor.id === selectedId) ??
    snapshot.monitors.find((monitor) => monitor.isPrimary) ??
    snapshot.monitors[0];
  const selectedIndex = selectedMonitor
    ? snapshot.monitors.findIndex((monitor) => monitor.id === selectedMonitor.id)
    : -1;
  const selectedAssignment = selectedMonitor
    ? snapshot.assignments[selectedMonitor.id]
    : undefined;

  const togglePaused = () => {
    void runAction(() => backend.setPaused(!snapshot.paused));
  };

  const chooseVideo = () => {
    if (!selectedMonitor) return;
    const monitorId = selectedMonitor.id;
    void runAction(async () => {
      const videoPath = await backend.pickVideo();
      if (!videoPath) return backend.getSnapshot();
      return backend.assignVideo(monitorId, videoPath);
    });
  };

  const clearVideo = () => {
    if (!selectedMonitor) return;
    const monitorId = selectedMonitor.id;
    void runAction(() => backend.clearVideo(monitorId));
  };

  const setFit = (fit: FitMode) => {
    if (!selectedMonitor) return;
    const monitorId = selectedMonitor.id;
    void runAction(() => backend.setFit(monitorId, fit));
  };

  const addDisplay = () => {
    if (!backend.addMockDisplay) return;
    const add = backend.addMockDisplay.bind(backend);
    void runAction(() => add());
  };

  const removeDisplay = () => {
    if (!selectedMonitor || !backend.removeMockDisplay) return;
    const monitorId = selectedMonitor.id;
    const remove = backend.removeMockDisplay.bind(backend);
    void runAction(() => remove(monitorId));
  };

  const detectDisplays = () => {
    if (!backend.detectDisplays) return;
    const detect = backend.detectDisplays.bind(backend);
    void runAction(() => detect());
  };

  return (
    <div className="app-shell">
      <Sidebar
        snapshot={snapshot}
        mode={backend.mode}
        busy={busy}
        onTogglePaused={togglePaused}
        onToggleStartup={() => void runAction(() => backend.setStartupEnabled(!snapshot.startupEnabled))}
        onSetPetMode={(mode: PetMode) => void runAction(() => backend.setPetMode(mode))}
      />

      <main className="main">
        <header className="topbar">
          <div className="topbar-copy">
            <span className="eyebrow">Wallpaper settings</span>
            <h1>Displays</h1>
            <p>One wallpaper per screen. Everything runs behind your icons.</p>
          </div>
          <span className={`mode-pill mode-${backend.mode}`}>
            {backend.mode === "mock" ? <FlaskIcon /> : <span className="mode-light" aria-hidden="true" />}
            {backend.mode === "mock" ? "Preview mode" : "Windows engine"}
          </span>
        </header>

        {snapshot.engine.autoPausedDisplay && (
          <div className="banner" role="status">
            <PauseIcon />
            <span>
              <strong>Fullscreen app in focus.</strong> That display is paused and will resume
              automatically.
            </span>
          </div>
        )}

        <div className="workspace">
          <DisplayMap
            monitors={snapshot.monitors}
            assignments={snapshot.assignments}
            errors={snapshot.engine.errors}
            selectedId={selectedMonitor?.id}
            paused={snapshot.paused}
            autoPausedDisplay={snapshot.engine.autoPausedDisplay}
            mode={backend.mode}
            previewSrcFor={(monitorId) => backend.previewSrc?.(monitorId)}
            busy={busy}
            onSelect={setSelectedId}
            onAddDisplay={addDisplay}
            onRemoveDisplay={removeDisplay}
            onDetectDisplays={detectDisplays}
          />

          <MonitorInspector
            monitor={selectedMonitor}
            index={selectedIndex}
            assignment={selectedAssignment}
            previewSrc={selectedMonitor ? backend.previewSrc?.(selectedMonitor.id) : undefined}
            error={selectedMonitor ? snapshot.engine.errors[selectedMonitor.id] : undefined}
            paused={snapshot.paused}
            autoPausedDisplay={snapshot.engine.autoPausedDisplay}
            mode={backend.mode}
            busy={busy}
            onChoose={chooseVideo}
            onClear={clearVideo}
            onFit={setFit}
          />
        </div>
      </main>

      {actionError && (
        <div className="toast" role="alert">
          <AlertIcon />
          <span>{actionError}</span>
          <button
            type="button"
            className="toast-close"
            onClick={() => setActionError(null)}
            aria-label="Dismiss error"
          >
            <CloseIcon />
          </button>
        </div>
      )}
    </div>
  );
}
