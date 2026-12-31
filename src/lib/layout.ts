import type { Monitor } from "../types";

export interface DesktopBounds {
  minX: number;
  minY: number;
  width: number;
  height: number;
}

export interface MonitorRect {
  left: number;
  top: number;
  width: number;
  height: number;
}

export interface DesktopLayout {
  bounds: DesktopBounds;
  /** CSS pixels per virtual-desktop pixel. */
  scale: number;
  rects: Record<string, MonitorRect>;
}

export function desktopBounds(monitors: Monitor[]): DesktopBounds {
  if (monitors.length === 0) {
    return { minX: 0, minY: 0, width: 1, height: 1 };
  }

  let minX = Infinity;
  let minY = Infinity;
  let maxX = -Infinity;
  let maxY = -Infinity;

  for (const monitor of monitors) {
    minX = Math.min(minX, monitor.x);
    minY = Math.min(minY, monitor.y);
    maxX = Math.max(maxX, monitor.x + monitor.width);
    maxY = Math.max(maxY, monitor.y + monitor.height);
  }

  return { minX, minY, width: maxX - minX, height: maxY - minY };
}

/**
 * Arranges monitors the way Windows sees them: coordinates come straight from
 * the OS, including negative origins and vertical displays, scaled to fit.
 */
export function computeDesktopLayout(
  monitors: Monitor[],
  stageWidth: number,
  stageHeight: number,
  padding = 24,
): DesktopLayout {
  const bounds = desktopBounds(monitors);
  const usableWidth = Math.max(0, stageWidth - padding * 2);
  const usableHeight = Math.max(0, stageHeight - padding * 2);
  const scale =
    usableWidth > 0 && usableHeight > 0
      ? Math.min(usableWidth / bounds.width, usableHeight / bounds.height)
      : 0;

  const drawnWidth = bounds.width * scale;
  const drawnHeight = bounds.height * scale;
  const offsetX = padding + (usableWidth - drawnWidth) / 2;
  const offsetY = padding + (usableHeight - drawnHeight) / 2;

  const rects: Record<string, MonitorRect> = {};
  for (const monitor of monitors) {
    rects[monitor.id] = {
      left: offsetX + (monitor.x - bounds.minX) * scale,
      top: offsetY + (monitor.y - bounds.minY) * scale,
      width: monitor.width * scale,
      height: monitor.height * scale,
    };
  }

  return { bounds, scale, rects };
}
