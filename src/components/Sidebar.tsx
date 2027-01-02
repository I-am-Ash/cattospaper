import type { BackendMode, PetMode, Snapshot } from "../types";
import { formatWorkingSet } from "../lib/format";
import { CatMark, MonitorIcon, PauseIcon, PlayIcon } from "./Icons";

interface SidebarProps {
  snapshot: Snapshot;
  mode: BackendMode;
  busy: boolean;
  onTogglePaused: () => void;
  onToggleStartup: () => void;
  onSetPetMode: (mode: PetMode) => void;
}

const PET_OPTIONS: Array<{ value: PetMode; label: string }> = [
  { value: "off", label: "Off" },
  { value: "cat", label: "Cat" },
  { value: "dog", label: "Dog" },
];

const MEMORY_TARGET_MB = 100;

export function Sidebar({ snapshot, mode, busy, onTogglePaused, onToggleStartup, onSetPetMode }: SidebarProps) {
  const assignedCount = snapshot.monitors.filter(
    (monitor) => snapshot.assignments[monitor.id]?.videoPath,
  ).length;
  const { workingSetMb, autoPausedDisplay, running } = snapshot.engine;

  let tone: "playing" | "paused" | "warning" | "idle" = "idle";
  let title = "Standing by";
  let detail = "Pick a display and give it a video.";

  if (!running) {
    title = "Engine offline";
    detail = "Playback is not running right now.";
  } else if (snapshot.paused) {
    tone = "paused";
    title = "Paused";
    detail = "Wallpapers hold their current frame.";
  } else if (Object.keys(snapshot.engine.errors).length > 0) {
    tone = "warning";
    title = "Needs attention";
    detail = "Open the marked display for details.";
  } else if (autoPausedDisplay) {
    tone = "warning";
    title = "Paused for fullscreen";
    detail = "Only the covered display is paused.";
  } else if (assignedCount > 0) {
    tone = "playing";
    title = "Playing";
    detail =
      assignedCount === snapshot.monitors.length
        ? "Every display is lit up."
        : `${assignedCount} of ${snapshot.monitors.length} displays lit up.`;
  }

  const memoryPercent =
    workingSetMb === null
      ? 0
      : Math.min(100, Math.max(3, (workingSetMb / MEMORY_TARGET_MB) * 100));

  return (
    <aside className="sidebar">
      <div className="brand">
        <CatMark className="brand-mark" />
        <div className="brand-copy">
          <span className="brand-name">Cattos Paper</span>
          <span className="brand-tag">Live wallpaper, quietly.</span>
        </div>
      </div>

      <div className="sidebar-label">Engine</div>
      <section className={`engine-card tone-${tone}`} aria-label="Engine status">
        <div className="engine-state">
          <span className="status-orb" aria-hidden="true">
            <span />
          </span>
          <div>
            <strong>{title}</strong>
            <p>{detail}</p>
          </div>
        </div>

        <button
          type="button"
          className="pause-button"
          onClick={onTogglePaused}
          disabled={busy}
          aria-pressed={snapshot.paused}
        >
          {snapshot.paused ? <PlayIcon /> : <PauseIcon />}
          <span>{snapshot.paused ? "Resume playback" : "Pause playback"}</span>
        </button>

        <label className="startup-option">
          <input
            type="checkbox"
            checked={snapshot.startupEnabled}
            onChange={onToggleStartup}
            disabled={busy}
          />
          <span>Start with Windows</span>
        </label>

        <div className="pet-control">
          <span className="pet-label" id="pet-label">
            Desktop pet
          </span>
          <div className="segmented segmented-3" role="radiogroup" aria-labelledby="pet-label">
            {PET_OPTIONS.map((option) => (
              <button
                key={option.value}
                type="button"
                role="radio"
                aria-checked={snapshot.petMode === option.value}
                className={snapshot.petMode === option.value ? "is-active" : undefined}
                onClick={() => onSetPetMode(option.value)}
                disabled={busy}
              >
                <span>{option.label}</span>
              </button>
            ))}
          </div>
          <p className="pet-help">Stops automatically while a game is fullscreen.</p>
        </div>

        <dl className="engine-facts">
          <div>
            <dt>Active displays</dt>
            <dd>
              {assignedCount}
              <span> / {snapshot.monitors.length}</span>
            </dd>
          </div>
          <div>
            <dt>Backend</dt>
            <dd>{mode === "mock" ? "Preview mock" : "MF · D3D11"}</dd>
          </div>
        </dl>

        <div className="memory">
          <div className="memory-head">
            <span>Engine memory</span>
            <strong>{formatWorkingSet(workingSetMb)}</strong>
          </div>
          <div
            className="memory-bar"
            role="meter"
            aria-label={
              mode === "mock"
                ? "Mock engine memory estimate against 20 megabyte target"
                : "Engine memory against 20 megabyte target"
            }
            aria-valuemin={0}
            aria-valuemax={MEMORY_TARGET_MB}
            aria-valuenow={workingSetMb ?? 0}
          >
            <span style={{ width: `${memoryPercent}%` }} />
          </div>
          <div className="memory-foot">
            <span>{mode === "mock" ? "Mock estimate" : "Working set"}</span>
            <span>Goal &lt; {MEMORY_TARGET_MB} MB</span>
          </div>
        </div>
      </section>

      <div className="sidebar-spacer" />

      <div className="sidebar-note">
        <span className="note-icon" aria-hidden="true">
          <MonitorIcon />
        </span>
        <p>
          Closing Settings destroys the WebView2 UI. Only the tray and the tiny Rust engine stay
          resident.
        </p>
      </div>

      <div className="sidebar-footer">
        <span>v{snapshot.version}</span>
        <span>MIT licensed</span>
      </div>
    </aside>
  );
}
