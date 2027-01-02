import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import type { FitMode, PetMode, Snapshot } from "../types";
import type { Backend } from "./backend";

const VIDEO_EXTENSIONS = ["mp4", "m4v", "mov", "wmv", "avi", "mkv", "webm", "jpg", "jpeg", "png", "bmp"];

/** Talks to the Rust side. Commands live in `src-tauri/src/commands.rs`. */
export class TauriBackend implements Backend {
  readonly mode = "tauri" as const;

  getSnapshot(): Promise<Snapshot> {
    return invoke<Snapshot>("get_snapshot");
  }

  detectDisplays(): Promise<Snapshot> {
    return invoke<Snapshot>("detect_displays");
  }

  subscribe(listener: (snapshot: Snapshot) => void): () => void {
    let unlisten: UnlistenFn | undefined;
    let disposed = false;

    void listen<Snapshot>("snapshot", (event) => listener(event.payload))
      .then((stop) => {
        if (disposed) stop();
        else unlisten = stop;
      })
      .catch((error: unknown) => {
        console.error("Failed to listen for Cattos Paper snapshots", error);
      });

    return () => {
      disposed = true;
      unlisten?.();
    };
  }

  async pickVideo(): Promise<string | null> {
    const selected = await open({
      multiple: false,
      directory: false,
      title: "Choose a wallpaper video",
      filters: [{ name: "Video or photo", extensions: VIDEO_EXTENSIONS }],
    });
    return typeof selected === "string" ? selected : null;
  }

  assignVideo(monitorId: string, videoPath: string): Promise<Snapshot> {
    return invoke<Snapshot>("assign_video", { monitorId, videoPath });
  }

  clearVideo(monitorId: string): Promise<Snapshot> {
    return invoke<Snapshot>("clear_video", { monitorId });
  }

  setFit(monitorId: string, fit: FitMode): Promise<Snapshot> {
    return invoke<Snapshot>("set_fit", { monitorId, fit });
  }

  setStartupEnabled(enabled: boolean): Promise<Snapshot> {
    return invoke<Snapshot>("set_startup_enabled", { enabled });
  }

  setPetMode(mode: PetMode): Promise<Snapshot> {
    return invoke<Snapshot>("set_pet_mode", { mode });
  }

  setPaused(paused: boolean): Promise<Snapshot> {
    return invoke<Snapshot>("set_paused", { paused });
  }
}
