import type { Backend } from "./backend";
import { MockBackend } from "./mockBackend";
import { TauriBackend } from "./tauriBackend";

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export function createBackend(): Backend {
  return isTauriRuntime() ? new TauriBackend() : new MockBackend();
}
