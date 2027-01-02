import type { BackendMode, FitMode, PetMode, Snapshot } from "../types";

export interface Backend {
  readonly mode: BackendMode;

  getSnapshot(): Promise<Snapshot>;
  /** Subscribes to engine/tray pushes. Returns an unsubscribe function. */
  subscribe(listener: (snapshot: Snapshot) => void): () => void;

  pickVideo(): Promise<string | null>;
  assignVideo(monitorId: string, videoPath: string): Promise<Snapshot>;
  clearVideo(monitorId: string): Promise<Snapshot>;
  setFit(monitorId: string, fit: FitMode): Promise<Snapshot>;
  setPaused(paused: boolean): Promise<Snapshot>;
  setPetMode(mode: PetMode): Promise<Snapshot>;
  setStartupEnabled(enabled: boolean): Promise<Snapshot>;

  /** Mock-only: a local object URL for the picked file (native paths cannot be loaded by WebView2). */
  previewSrc?(monitorId: string): string | undefined;
  addMockDisplay?(): Promise<Snapshot>;
  removeMockDisplay?(monitorId: string): Promise<Snapshot>;
  /** Native-only: re-enumerate connected displays and return the fresh snapshot. */
  detectDisplays?(): Promise<Snapshot>;
}

export function defaultSelection(snapshot: Snapshot): string | undefined {
  return snapshot.monitors.find((monitor) => monitor.isPrimary)?.id ?? snapshot.monitors[0]?.id;
}
