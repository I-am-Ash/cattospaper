import { describe, expect, it } from "vitest";
import type { Monitor } from "../types";
import { computeDesktopLayout, desktopBounds } from "./layout";

const monitors: Monitor[] = [
  { id: "main", name: "Main", x: 0, y: 0, width: 2560, height: 1440, isPrimary: true },
  { id: "left", name: "Left", x: -1920, y: 180, width: 1920, height: 1080, isPrimary: false },
  { id: "portrait", name: "Portrait", x: 2560, y: -240, width: 1200, height: 1920, isPrimary: false },
];

describe("desktopBounds", () => {
  it("includes negative origins, offsets and portrait tails", () => {
    expect(desktopBounds(monitors)).toEqual({
      minX: -1920,
      minY: -240,
      width: 5680,
      height: 1920,
    });
  });

  it("returns a non-zero fallback for zero displays", () => {
    expect(desktopBounds([])).toEqual({ minX: 0, minY: 0, width: 1, height: 1 });
  });
});

describe("computeDesktopLayout", () => {
  it("fits every display inside the padded stage while keeping aspect ratios", () => {
    const stage = { width: 600, height: 360, padding: 24 };
    const layout = computeDesktopLayout(monitors, stage.width, stage.height, stage.padding);

    expect(layout.bounds.width).toBe(5680);
    expect(layout.scale).toBeGreaterThan(0);

    for (const monitor of monitors) {
      const rect = layout.rects[monitor.id];
      expect(rect.left).toBeGreaterThanOrEqual(stage.padding - 0.001);
      expect(rect.top).toBeGreaterThanOrEqual(stage.padding - 0.001);
      expect(rect.left + rect.width).toBeLessThanOrEqual(stage.width - stage.padding + 0.001);
      expect(rect.top + rect.height).toBeLessThanOrEqual(stage.height - stage.padding + 0.001);
      expect(rect.width / rect.height).toBeCloseTo(monitor.width / monitor.height, 5);
    }
  });

  it("preserves the relative positions reported by Windows", () => {
    const layout = computeDesktopLayout(monitors, 600, 400, 20);
    const portrait = layout.rects.portrait;
    const main = layout.rects.main;
    const left = layout.rects.left;

    // Portrait starts above the main screen, and the left screen sits lower than both.
    expect(portrait.top).toBeLessThan(main.top);
    expect(left.top).toBeGreaterThan(main.top);
    // Left is left of main; portrait is right of main.
    expect(left.left + left.width).toBeCloseTo(main.left, 5);
    expect(main.left + main.width).toBeCloseTo(portrait.left, 5);
  });

  it("scales down cleanly as more displays are added", () => {
    const one = computeDesktopLayout([monitors[0]], 600, 400, 20);
    const two = computeDesktopLayout([...monitors, { ...monitors[0], id: "extra", x: 5120 }], 600, 400, 20);
    expect(two.scale).toBeLessThan(one.scale);
    for (const rect of Object.values(two.rects)) {
      expect(rect.width).toBeGreaterThan(0);
      expect(rect.height).toBeGreaterThan(0);
    }
  });

  it("handles an empty monitor list and zero-size stages without NaN", () => {
    const empty = computeDesktopLayout([], 600, 400, 20);
    expect(empty.rects).toEqual({});

    const collapsed = computeDesktopLayout(monitors, 0, 0, 20);
    expect(collapsed.scale).toBe(0);
    expect(Number.isFinite(collapsed.rects.main.left)).toBe(true);
  });
});
