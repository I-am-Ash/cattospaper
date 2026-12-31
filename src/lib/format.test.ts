import { describe, expect, it } from "vitest";
import {
  basename,
  extension,
  fitCopy,
  formatResolution,
  formatWorkingSet,
  errorMessage,
} from "./format";

describe("format helpers", () => {
  it("takes the file name from Windows and POSIX paths", () => {
    expect(basename("C:\\Wallpapers\\misty-pines.mp4")).toBe("misty-pines.mp4");
    expect(basename("/home/me/videos/loop.webm")).toBe("loop.webm");
    expect(basename("nested/mixed\\clip.mov")).toBe("clip.mov");
    expect(basename("C:\\Wallpapers\\")).toBe("Wallpapers");
    expect(basename("just-a-name.mp4")).toBe("just-a-name.mp4");
  });

  it("reports uppercase extensions and falls back for extensionless names", () => {
    expect(extension("C:\\clips\\Night Drive.MP4")).toBe("MP4");
    expect(extension("C:\\clips\\archive.tar.webm")).toBe("WEBM");
    expect(extension("C:\\clips\\noextension")).toBe("VIDEO");
    expect(extension(".hidden")).toBe("VIDEO");
  });

  it("formats resolutions, memory and fit copy", () => {
    expect(formatResolution({ width: 2560, height: 1440 })).toBe("2560 × 1440");
    expect(formatWorkingSet(8.3)).toBe("8.3 MB");
    expect(formatWorkingSet(null)).toBe("—");
    expect(fitCopy("cover")).toMatch(/crops/i);
    expect(fitCopy("contain")).toMatch(/black bars/i);
  });

  it("normalizes thrown values for the error toast", () => {
    expect(errorMessage(new Error("disk full"))).toBe("disk full");
    expect(errorMessage("plain message")).toBe("plain message");
    expect(errorMessage({ nope: true })).toMatch(/Something went wrong/);
  });
});
