import type { FitMode, Monitor } from "../types";

export function basename(path: string): string {
  const trimmed = path.replace(/[\\/]+$/, "");
  const parts = trimmed.split(/[\\/]/);
  return parts[parts.length - 1] || path;
}

export function extension(path: string): string {
  const name = basename(path);
  const dot = name.lastIndexOf(".");
  return dot > 0 ? name.slice(dot + 1).toUpperCase() : "VIDEO";
}

export function formatResolution(monitor: Pick<Monitor, "width" | "height">): string {
  return `${monitor.width} × ${monitor.height}`;
}

export function formatWorkingSet(mb: number | null): string {
  return mb === null ? "—" : `${mb.toFixed(1)} MB`;
}

export function fitCopy(fit: FitMode): string {
  return fit === "cover"
    ? "Fills the whole screen and crops any overhanging edges."
    : "Shows the entire frame, with black bars where the aspect ratios differ.";
}

export function errorMessage(error: unknown): string {
  if (typeof error === "string") return error;
  if (error instanceof Error) return error.message;
  return "Something went wrong. Please try again.";
}
