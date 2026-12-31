import type { Assignment, BackendMode, Monitor } from "../types";
import { basename, formatResolution } from "../lib/format";
import { computeDesktopLayout, desktopBounds } from "../lib/layout";
import { useElementSize } from "../hooks/useElementSize";
import {
  FilmIcon,
  FlaskIcon,
  MinusIcon,
  MonitorIcon,
  PlusIcon,
  RefreshIcon,
  StarIcon,
} from "./Icons";
import { PreviewVideo } from "./PreviewVideo";

interface DisplayMapProps {
  monitors: Monitor[];
  assignments: Record<string, Assignment>;
  errors: Record<string, string>;
  selectedId: string | undefined;
  paused: boolean;
  autoPausedDisplay: string | null;
  mode: BackendMode;
  previewSrcFor: (monitorId: string) => string | undefined;
  busy: boolean;
  onSelect: (monitorId: string) => void;
  onAddDisplay: () => void;
  onRemoveDisplay: () => void;
  onDetectDisplays: () => void;
}

type MonitorStatus = "live" | "paused" | "empty" | "error";

const STATUS_TEXT: Record<MonitorStatus, { short: string; long: string }> = {
  live: { short: "LIVE", long: "Playing" },
  paused: { short: "PAUSED", long: "Paused" },
  empty: { short: "EMPTY", long: "No wallpaper" },
  error: { short: "ERROR", long: "Error" },
};

const STAGE_FALLBACK = { width: 560, height: 390 };
const SCENE_COUNT = 4;

function ScreenArt({
  status,
  index,
  previewSrc,
  fit,
}: {
  status: MonitorStatus;
  index: number;
  previewSrc: string | undefined;
  fit: Assignment["fit"];
}) {
  if (status === "empty") {
    return (
      <span className="screen-empty" aria-hidden="true">
        <MonitorIcon />
      </span>
    );
  }

  if (previewSrc) {
    return (
      <PreviewVideo
        className="screen-video"
        src={previewSrc}
        fit={fit}
        playing={status === "live"}
      />
    );
  }

  return (
    <span className={`aurora scene-${index % SCENE_COUNT}`} aria-hidden="true">
      <span className="aurora-blob blob-a" />
      <span className="aurora-blob blob-b" />
      <span className="aurora-blob blob-c" />
      <span className="aurora-glow" />
    </span>
  );
}

export function DisplayMap({
  monitors,
  assignments,
  errors,
  selectedId,
  paused,
  autoPausedDisplay,
  mode,
  previewSrcFor,
  busy,
  onSelect,
  onAddDisplay,
  onRemoveDisplay,
  onDetectDisplays,
}: DisplayMapProps) {
  const [stageRef, stageSize] = useElementSize<HTMLDivElement>(STAGE_FALLBACK);
  const layout = computeDesktopLayout(monitors, stageSize.width, stageSize.height, 26);
  const bounds = desktopBounds(monitors);

  const statusFor = (monitorId: string): MonitorStatus => {
    const assignment = assignments[monitorId];
    if (!assignment?.videoPath) return "empty";
    if (errors[monitorId]) return "error";
    return paused || autoPausedDisplay === monitorId ? "paused" : "live";
  };

  const assignedCount = monitors.filter((monitor) => assignments[monitor.id]?.videoPath).length;
  const playingCount = monitors.filter((monitor) => statusFor(monitor.id) === "live").length;
  const pausedCount = monitors.filter((monitor) => statusFor(monitor.id) === "paused").length;
  const openCount = monitors.length - assignedCount;

  return (
    <section className="panel topology" aria-labelledby="layout-title">
      <header className="panel-head">
        <div>
          <h2 id="layout-title">Desktop layout</h2>
          <p>Arranged the way Windows sees your screens.</p>
        </div>
        {mode !== "mock" && (
          <button
            type="button"
            className="button ghost small"
            onClick={onDetectDisplays}
            disabled={busy}
            title="Re-scan connected displays and their resolutions"
          >
            <RefreshIcon />
            <span>Detect</span>
          </button>
        )}
      </header>

      {mode === "mock" && (
        <div className="mock-toolbar" role="group" aria-label="Mock display controls">
          <span className="mock-toolbar-label">
            <FlaskIcon />
            <span>Mock controls</span>
          </span>
          <div className="mock-toolbar-actions">
            <button type="button" className="button ghost small" onClick={onAddDisplay} disabled={busy}>
              <PlusIcon />
              <span>Add mock display</span>
            </button>
            <button
              type="button"
              className="button ghost small"
              onClick={onRemoveDisplay}
              disabled={busy || monitors.length <= 1 || !selectedId}
            >
              <MinusIcon />
              <span>Remove mock display</span>
            </button>
          </div>
        </div>
      )}

      <div className="map-stage" ref={stageRef}>
        {monitors.length === 0 ? (
          <div className="map-empty">
            <MonitorIcon />
            <p>No displays detected yet.</p>
          </div>
        ) : (
          <div className="map-canvas" role="group" aria-label="Virtual desktop layout">
            {monitors.map((monitor, index) => {
              const rect = layout.rects[monitor.id];
              const assignment = assignments[monitor.id];
              const status = statusFor(monitor.id);
              const selected = monitor.id === selectedId;
              const compact = rect.width < 150 || rect.height < 92;
              const tiny = rect.width < 96 || rect.height < 64;
              const videoName = assignment?.videoPath ? basename(assignment.videoPath) : null;
              const label = `Display ${index + 1}: ${monitor.name}, ${monitor.width} by ${monitor.height}${
                videoName ? `, ${STATUS_TEXT[status].long} ${videoName}` : ", no wallpaper"
              }`;

              return (
                <button
                  key={monitor.id}
                  type="button"
                  className={[
                    "monitor",
                    selected ? "is-selected" : "",
                    compact ? "is-compact" : "",
                    tiny ? "is-tiny" : "",
                  ]
                    .filter(Boolean)
                    .join(" ")}
                  style={{
                    left: `${rect.left}px`,
                    top: `${rect.top}px`,
                    width: `${rect.width}px`,
                    height: `${rect.height}px`,
                  }}
                  onClick={() => onSelect(monitor.id)}
                  aria-pressed={selected}
                  aria-label={label}
                  title={videoName ? `${monitor.name} — ${videoName}` : monitor.name}
                >
                  <span className={`monitor-screen state-${status}`}>
                    <ScreenArt
                      status={status}
                      index={index}
                      previewSrc={previewSrcFor(monitor.id)}
                      fit={assignment?.fit ?? "cover"}
                    />
                    <span className="monitor-scrim" aria-hidden="true" />

                    <span className="monitor-topline">
                      <span className="monitor-index">{index + 1}</span>
                      {monitor.isPrimary && !tiny && (
                        <span className="monitor-primary" title="Primary display">
                          <StarIcon />
                        </span>
                      )}
                    </span>

                    <span className={`monitor-state state-${status}`}>
                      <span className="state-dot" aria-hidden="true" />
                      <span className="state-text">{STATUS_TEXT[status].short}</span>
                    </span>

                    {!tiny && (
                      <span className="monitor-caption">
                        <span className="monitor-name">
                          {compact ? `Display ${index + 1}` : monitor.name}
                        </span>
                        {!compact && (
                          <span className="monitor-res">{formatResolution(monitor)}</span>
                        )}
                      </span>
                    )}
                  </span>
                </button>
              );
            })}
          </div>
        )}
      </div>

      <div className="topology-summary">
        <span>
          <strong>{monitors.length}</strong> {monitors.length === 1 ? "display" : "displays"}
          {monitors.length > 0 && (
            <>
              {" "}
              · {bounds.width.toLocaleString("en-US")} × {bounds.height.toLocaleString("en-US")} virtual
              canvas
            </>
          )}
        </span>
        <span className="summary-counts">
          <span>
            <i className="legend-dot live" aria-hidden="true" />
            {playingCount} playing
          </span>
          {pausedCount > 0 && (
            <span>
              <i className="legend-dot paused" aria-hidden="true" />
              {pausedCount} paused
            </span>
          )}
          <span>
            <i className="legend-dot open" aria-hidden="true" />
            {openCount} open
          </span>
        </span>
      </div>

      <div className="display-list" aria-label="Displays">
        {monitors.map((monitor, index) => {
          const assignment = assignments[monitor.id];
          const videoPath = assignment?.videoPath ?? null;
          const status = statusFor(monitor.id);
          const selected = monitor.id === selectedId;

          return (
            <button
              key={monitor.id}
              type="button"
              className={`display-row${selected ? " is-selected" : ""}`}
              onClick={() => onSelect(monitor.id)}
              aria-pressed={selected}
            >
              <span className="row-index">{index + 1}</span>
              <span className={`row-thumb scene-${index % SCENE_COUNT}${videoPath ? " is-filled" : ""}`}>
                {videoPath ? null : <MonitorIcon />}
              </span>
              <span className="row-copy">
                <span className="row-name">
                  {monitor.name}
                  {monitor.isPrimary && <span className="row-primary">Primary</span>}
                </span>
                <span className="row-sub">
                  {videoPath ? (
                    <>
                      <FilmIcon />
                      <span>{basename(videoPath)}</span>
                    </>
                  ) : (
                    `${formatResolution(monitor)} · No wallpaper`
                  )}
                </span>
              </span>
              <span className={`row-status state-${status}`}>
                <span className="state-dot" aria-hidden="true" />
                <span>{STATUS_TEXT[status].long}</span>
              </span>
            </button>
          );
        })}
      </div>

      {mode === "mock" && (
        <p className="mock-hint">
          <FlaskIcon />
          Preview data only. On Windows these displays come live from EnumDisplayMonitors.
        </p>
      )}
    </section>
  );
}
