export type FitMode = "cover" | "contain";

export type PetMode = "off" | "cat" | "dog";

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
  /** Display held because a fullscreen app covers it, or null. */
  autoPausedDisplay: string | null;
  /** Process working set in MiB, sampled on the native backend. */
  workingSetMb: number | null;
  errors: Record<string, string>;
}

export interface Snapshot {
  monitors: Monitor[];
  assignments: Record<string, Assignment>;
  /** User-requested pause, controlled from the UI or the tray. */
  paused: boolean;
  /** Whether the app is registered to start in the current Windows user session. */
  startupEnabled: boolean;
  /** Taskbar pet selection (auto-killed whenever a fullscreen game runs). */
  petMode: PetMode;
  engine: EngineStatus;
  version: string;
}
