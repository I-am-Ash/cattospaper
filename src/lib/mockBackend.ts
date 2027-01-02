import type { Assignment, FitMode, Monitor, PetMode, Snapshot } from "../types";
import type { Backend } from "./backend";

/**
 * Preview-only backend used by `npm run dev` outside Tauri. It mirrors the
 * native command surface closely enough to exercise every UI state on Linux.
 */
export class MockBackend implements Backend {
  readonly mode = "mock" as const;

  private monitors: Monitor[] = [
    {
      id: "mock-builtin",
      name: "Built-in Display",
      x: 0,
      y: 0,
      width: 2560,
      height: 1440,
      isPrimary: true,
    },
    {
      id: "mock-studio",
      name: "Studio 27″",
      x: -1920,
      y: 180,
      width: 1920,
      height: 1080,
      isPrimary: false,
    },
    {
      id: "mock-portrait",
      name: "Portrait Panel",
      x: 2560,
      y: -240,
      width: 1200,
      height: 1920,
      isPrimary: false,
    },
  ];

  private assignments: Record<string, Assignment> = {
    "mock-builtin": {
      videoPath: "C:\\Wallpapers\\misty-pines.mp4",
      fit: "cover",
    },
  };

  private paused = false;
  private startupEnabled = false;
  private petMode: PetMode = "off";
  private listeners = new Set<(snapshot: Snapshot) => void>();
  private previewUrls = new Map<string, string>();
  private pendingPick: { name: string; url: string } | null = null;
  private nextDisplayNumber = 4;

  private readonly addedSizes: Array<Pick<Monitor, "width" | "height">> = [
    { width: 1920, height: 1080 },
    { width: 1200, height: 1920 },
    { width: 1600, height: 900 },
  ];

  async getSnapshot(): Promise<Snapshot> {
    return this.snapshot();
  }

  subscribe(listener: (snapshot: Snapshot) => void): () => void {
    this.listeners.add(listener);
    return () => {
      this.listeners.delete(listener);
    };
  }

  async pickVideo(): Promise<string | null> {
    if (typeof document === "undefined") return null;

    return new Promise((resolve) => {
      const input = document.createElement("input");
      input.type = "file";
      input.accept = "video/*";
      input.style.display = "none";
      document.body.append(input);

      const finish = (value: string | null) => {
        input.remove();
        resolve(value);
      };

      input.addEventListener("change", () => {
        const file = input.files?.[0];
        if (!file) {
          finish(null);
          return;
        }
        if (this.pendingPick) URL.revokeObjectURL(this.pendingPick.url);
        this.pendingPick = { name: file.name, url: URL.createObjectURL(file) };
        finish(file.name);
      });
      input.addEventListener("cancel", () => finish(null));
      input.click();
    });
  }

  async assignVideo(monitorId: string, videoPath: string): Promise<Snapshot> {
    this.requireMonitor(monitorId);
    const existing = this.assignments[monitorId];
    this.assignments[monitorId] = {
      videoPath,
      fit: existing?.fit ?? "cover",
    };

    const previousUrl = this.previewUrls.get(monitorId);
    if (this.pendingPick && this.pendingPick.name === videoPath) {
      if (previousUrl) URL.revokeObjectURL(previousUrl);
      this.previewUrls.set(monitorId, this.pendingPick.url);
      this.pendingPick = null;
    } else {
      // A seeded or programmatic assignment has no local object URL; the CSS scene stands in for it.
      if (previousUrl) URL.revokeObjectURL(previousUrl);
      this.previewUrls.delete(monitorId);
    }

    return this.commit();
  }

  async clearVideo(monitorId: string): Promise<Snapshot> {
    this.requireMonitor(monitorId);
    const previousUrl = this.previewUrls.get(monitorId);
    if (previousUrl) URL.revokeObjectURL(previousUrl);
    this.previewUrls.delete(monitorId);
    delete this.assignments[monitorId];
    return this.commit();
  }

  async setFit(monitorId: string, fit: FitMode): Promise<Snapshot> {
    this.requireMonitor(monitorId);
    const existing = this.assignments[monitorId];
    this.assignments[monitorId] = {
      videoPath: existing?.videoPath ?? null,
      fit,
    };
    return this.commit();
  }

  async setStartupEnabled(enabled: boolean): Promise<Snapshot> {
    this.startupEnabled = enabled;
    return this.commit();
  }

  async setPaused(paused: boolean): Promise<Snapshot> {
    this.paused = paused;
    return this.commit();
  }

  async setPetMode(mode: PetMode): Promise<Snapshot> {
    this.petMode = mode;
    return this.commit();
  }

  async addMockDisplay(): Promise<Snapshot> {
    const rightEdge = Math.max(...this.monitors.map((monitor) => monitor.x + monitor.width));
    const topEdge = Math.min(...this.monitors.map((monitor) => monitor.y));
    const size = this.addedSizes[(this.nextDisplayNumber - 4) % this.addedSizes.length];
    const number = this.nextDisplayNumber;
    this.nextDisplayNumber += 1;

    this.monitors = [
      ...this.monitors,
      {
        id: `mock-added-${number}`,
        name: `Mock Display ${number}`,
        x: rightEdge,
        y: topEdge,
        width: size.width,
        height: size.height,
        isPrimary: false,
      },
    ];
    return this.commit();
  }

  async removeMockDisplay(monitorId: string): Promise<Snapshot> {
    if (this.monitors.length <= 1) {
      throw new Error("Keep at least one display in the preview.");
    }
    this.requireMonitor(monitorId);

    this.monitors = this.monitors.filter((monitor) => monitor.id !== monitorId);
    if (!this.monitors.some((monitor) => monitor.isPrimary)) {
      this.monitors = this.monitors.map((monitor, index) => ({
        ...monitor,
        isPrimary: index === 0,
      }));
    }

    delete this.assignments[monitorId];
    const previousUrl = this.previewUrls.get(monitorId);
    if (previousUrl) URL.revokeObjectURL(previousUrl);
    this.previewUrls.delete(monitorId);

    return this.commit();
  }

  previewSrc(monitorId: string): string | undefined {
    return this.previewUrls.get(monitorId);
  }

  private requireMonitor(monitorId: string): Monitor {
    const monitor = this.monitors.find((item) => item.id === monitorId);
    if (!monitor) throw new Error("That display is no longer connected.");
    return monitor;
  }

  private snapshot(): Snapshot {
    const assigned = Object.values(this.assignments).filter((item) => item.videoPath).length;
    return {
      monitors: this.monitors.map((monitor) => ({ ...monitor })),
      assignments: Object.fromEntries(
        Object.entries(this.assignments).map(([id, value]) => [id, { ...value }]),
      ),
      paused: this.paused,
      startupEnabled: this.startupEnabled,
      petMode: this.petMode,
      engine: {
        running: true,
        autoPausedDisplay: null,
        // Stand-in for the native process working set; the UI labels it as simulated.
        workingSetMb: Number((8.2 + Math.max(1, assigned) * 0.1).toFixed(1)),
        errors: {},
      },
      version: "0.1.0",
    };
  }

  private commit(): Snapshot {
    const snapshot = this.snapshot();
    for (const listener of this.listeners) listener(snapshot);
    return snapshot;
  }
}
