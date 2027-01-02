import type { Assignment, BackendMode, FitMode, Monitor } from "../types";
import { basename, extension, fitCopy, formatResolution } from "../lib/format";
import { AlertIcon, CropIcon, FilmIcon, MonitorIcon, TrashIcon } from "./Icons";
import { PreviewVideo } from "./PreviewVideo";

interface MonitorInspectorProps {
  monitor: Monitor | undefined;
  index: number;
  assignment: Assignment | undefined;
  previewSrc: string | undefined;
  error: string | undefined;
  paused: boolean;
  autoPausedDisplay: string | null;
  mode: BackendMode;
  busy: boolean;
  onChoose: () => void;
  onClear: () => void;
  onFit: (fit: FitMode) => void;
}

const FIT_OPTIONS: Array<{ value: FitMode; label: string }> = [
  { value: "cover", label: "Cover" },
  { value: "contain", label: "Contain" },
];

export function MonitorInspector({
  monitor,
  index,
  assignment,
  previewSrc,
  error,
  paused,
  autoPausedDisplay,
  mode,
  busy,
  onChoose,
  onClear,
  onFit,
}: MonitorInspectorProps) {
  if (!monitor) {
    return (
      <aside className="panel inspector inspector-blank" aria-label="Display settings">
        <span className="blank-icon">
          <MonitorIcon />
        </span>
        <h2>No display selected</h2>
        <p>Connect a screen or add a mock display in preview mode to get started.</p>
      </aside>
    );
  }

  const videoPath = assignment?.videoPath ?? null;
  const fit = assignment?.fit ?? "cover";
  const held = paused || autoPausedDisplay === monitor?.id;
  const state = error ? "error" : !videoPath ? "empty" : held ? "paused" : "live";
  const stateLabel = {
    error: "Playback issue",
    empty: "No wallpaper",
    paused: "Paused",
    live: "Playing",
  }[state];
  const sceneIndex = index % 4;

  return (
    <aside className="panel inspector" aria-labelledby="inspector-title">
      <header className="inspector-head">
        <div>
          <span className="eyebrow">Selected display</span>
          <div className="inspector-title-row">
            <span className="inspector-index">{index + 1}</span>
            <h2 id="inspector-title">{monitor.name}</h2>
          </div>
        </div>
        <span className={`status-chip state-${state}`}>
          <span className="state-dot" aria-hidden="true" />
          {stateLabel}
        </span>
      </header>

      <p className="inspector-meta">
        {formatResolution(monitor)}
        <span aria-hidden="true">·</span>
        {monitor.isPrimary ? "Primary display" : "Extended display"}
      </p>

      <div className={`inspector-preview scene-${sceneIndex} state-${state}`}>
        {!videoPath ? (
          <span className="preview-empty">
            <span className="preview-empty-icon">
              <FilmIcon />
            </span>
            <span>Nothing playing yet</span>
          </span>
        ) : previewSrc ? (
          <PreviewVideo
            className="preview-video"
            src={previewSrc}
            fit={fit}
            playing={state === "live"}
            label={`Preview of ${basename(videoPath)}`}
          />
        ) : (
          <span className="aurora" aria-hidden="true">
            <span className="aurora-blob blob-a" />
            <span className="aurora-blob blob-b" />
            <span className="aurora-blob blob-c" />
            <span className="aurora-glow" />
          </span>
        )}

        {videoPath && (
          <>
            <span className="preview-badge">{extension(videoPath)}</span>
            {held && !error && (
              <span className="preview-held" aria-hidden="true">
                Paused on frame
              </span>
            )}
          </>
        )}
      </div>

      <div className="field">
        <div className="field-head">
          <span className="field-label">Wallpaper video</span>
          {videoPath && (
            <button type="button" className="text-button danger" onClick={onClear} disabled={busy}>
              <TrashIcon />
              <span>Remove</span>
            </button>
          )}
        </div>

        <div className={`file-card${videoPath ? "" : " is-empty"}`}>
          <span className="file-icon" aria-hidden="true">
            <FilmIcon />
          </span>
          <span className="file-copy">
            <span className="file-name" title={videoPath ?? undefined}>
              {videoPath ? basename(videoPath) : "No video selected"}
            </span>
            <span className="file-sub">
              {!videoPath
                ? "Video, JPG, PNG or BMP"
                : /\.(jpe?g|png|bmp)$/i.test(videoPath)
                  ? "Photo set as the Windows wallpaper"
                  : "Loops silently on this display"}
            </span>
          </span>
        </div>

        <button type="button" className="button primary wide" onClick={onChoose} disabled={busy}>
          <FilmIcon />
          <span>{videoPath ? "Replace video" : "Choose video"}</span>
        </button>
      </div>

      {error && (
        <p className="inline-error" role="alert">
          <AlertIcon />
          <span>{error}</span>
        </p>
      )}

      <div className="field">
        <span className="field-label" id="fit-label">
          Screen fit
        </span>
        <div className="segmented" role="radiogroup" aria-labelledby="fit-label">
          {FIT_OPTIONS.map((option) => (
            <button
              key={option.value}
              type="button"
              role="radio"
              aria-checked={fit === option.value}
              className={fit === option.value ? "is-active" : undefined}
              onClick={() => onFit(option.value)}
              disabled={!videoPath || busy}
            >
              {option.value === "cover" ? <CropIcon /> : <MonitorIcon />}
              <span>{option.label}</span>
            </button>
          ))}
        </div>
        <p className="field-help">{fitCopy(fit)}</p>
      </div>

      <div className="inspector-spacer" />

      <p className="inspector-note">
        {mode === "mock"
          ? "Preview mode decodes video in your browser. The Windows build plays it natively with Media Foundation on D3D11."
          : "Media Foundation on D3D11 keeps playback on the GPU. Fullscreen apps pause it automatically."}
      </p>
    </aside>
  );
}
