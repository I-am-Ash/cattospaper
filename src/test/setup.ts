import "@testing-library/jest-dom/vitest";
import { cleanup } from "@testing-library/react";
import { afterEach, vi } from "vitest";

afterEach(() => {
  cleanup();
});

// jsdom has no media playback implementation; tests never wait on real frames.
Object.defineProperty(HTMLMediaElement.prototype, "play", {
  configurable: true,
  value: vi.fn().mockResolvedValue(undefined),
});

Object.defineProperty(HTMLMediaElement.prototype, "pause", {
  configurable: true,
  value: vi.fn(),
});

if (!URL.createObjectURL) {
  URL.createObjectURL = vi.fn(() => "blob:cattos-paper-test");
  URL.revokeObjectURL = vi.fn();
}
