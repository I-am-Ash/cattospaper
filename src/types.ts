export type FitMode = "cover" | "contain";

export type BackendMode = "mock" | "tauri";

export interface Monitor {
  id: string;
  name: string;
  x: number;
  y: number;
  width: number;
  height: number;
  isPrimary: boolean;
}

export interface Assignment {
  videoPath: string | null;
  fit: FitMode;
}

export interface EngineStatus {
  running: boolean;
  /** True when a fullscreen app owns the foreground and playback is held. */
  autoPaused: boolean;
  /** Process working set in MiB, sampled on the native backend. */
  workingSetMb: number | null;
  errors: Record<string, string>;
}

export interface Snapshot {
  monitors: Monitor[];
  assignments: Record<string, Assignment>;
  /** User-requested pause, controlled from the UI or the tray. */
  paused: boolean;
  engine: EngineStatus;
  version: string;
}
