import { describe, expect, it, vi } from "vitest";
import { MockBackend } from "./mockBackend";

describe("MockBackend", () => {
  it("starts with three mock displays and one seeded wallpaper", async () => {
    const backend = new MockBackend();
    const snapshot = await backend.getSnapshot();

    expect(backend.mode).toBe("mock");
    expect(snapshot.monitors).toHaveLength(3);
    expect(snapshot.monitors.filter((monitor) => monitor.isPrimary)).toHaveLength(1);
    expect(snapshot.assignments["mock-builtin"]?.videoPath).toMatch(/misty-pines\.mp4$/);
    expect(snapshot.paused).toBe(false);
    expect(snapshot.engine.autoPausedDisplay).toBeNull();
    expect(snapshot.engine.workingSetMb).toBeGreaterThan(0);
  });

  it("returns defensive copies so callers cannot mutate engine state", async () => {
    const backend = new MockBackend();
    const first = await backend.getSnapshot();
    first.monitors[0].name = "Tampered";
    first.assignments["mock-builtin"].videoPath = null;
    const second = await backend.getSnapshot();
    expect(second.monitors[0].name).toBe("Built-in Display");
    expect(second.assignments["mock-builtin"].videoPath).toMatch(/misty-pines/);
  });

  it("adds displays to the right of the current desktop and removes them again", async () => {
    const backend = new MockBackend();
    const before = await backend.getSnapshot();
    const rightEdge = Math.max(...before.monitors.map((monitor) => monitor.x + monitor.width));
    const topEdge = Math.min(...before.monitors.map((monitor) => monitor.y));

    const added = await backend.addMockDisplay();
    expect(added.monitors).toHaveLength(4);
    const newMonitor = added.monitors[3];
    expect(newMonitor.id).toBe("mock-added-4");
    expect(newMonitor.x).toBe(rightEdge);
    expect(newMonitor.y).toBe(topEdge);
    expect(newMonitor.isPrimary).toBe(false);

    const removed = await backend.removeMockDisplay(newMonitor.id);
    expect(removed.monitors.map((monitor) => monitor.id)).toEqual([
      "mock-builtin",
      "mock-studio",
      "mock-portrait",
    ]);
  });

  it("can attach a wallpaper to an added display and keep it through a removal of another", async () => {
    const backend = new MockBackend();
    await backend.addMockDisplay();
    await backend.assignVideo("mock-added-4", "D:\\Clips\\tide.mp4");
    let snapshot = await backend.setFit("mock-added-4", "contain");
    expect(snapshot.assignments["mock-added-4"]).toEqual({
      videoPath: "D:\\Clips\\tide.mp4",
      fit: "contain",
    });

    snapshot = await backend.removeMockDisplay("mock-studio");
    expect(snapshot.assignments["mock-added-4"]?.videoPath).toBe("D:\\Clips\\tide.mp4");
    expect(snapshot.monitors.some((monitor) => monitor.id === "mock-studio")).toBe(false);
  });

  it("promotes a remaining display to primary when the primary is removed", async () => {
    const backend = new MockBackend();
    let snapshot = await backend.removeMockDisplay("mock-builtin");
    expect(snapshot.monitors[0]).toMatchObject({ id: "mock-studio", isPrimary: true });
    expect(snapshot.monitors.filter((monitor) => monitor.isPrimary)).toHaveLength(1);

    await backend.removeMockDisplay("mock-portrait");
    await expect(backend.removeMockDisplay("mock-studio")).rejects.toThrow(/at least one display/i);

    snapshot = await backend.getSnapshot();
    expect(snapshot.monitors).toHaveLength(1);
  });

  it("keeps fit when replacing a video and clears assignments completely", async () => {
    const backend = new MockBackend();
    await backend.setFit("mock-builtin", "contain");
    let snapshot = await backend.assignVideo("mock-builtin", "D:\\Clips\\new.mp4");
    expect(snapshot.assignments["mock-builtin"]).toEqual({
      videoPath: "D:\\Clips\\new.mp4",
      fit: "contain",
    });

    snapshot = await backend.clearVideo("mock-builtin");
    expect(snapshot.assignments["mock-builtin"]).toBeUndefined();
    await expect(backend.assignVideo("missing", "x.mp4")).rejects.toThrow(/no longer connected/i);
  });

  it("notifies subscribers of every commit until they unsubscribe", async () => {
    const backend = new MockBackend();
    const listener = vi.fn();
    const unsubscribe = backend.subscribe(listener);

    await backend.setPaused(true);
    expect(listener).toHaveBeenCalledTimes(1);
    expect(listener.mock.calls[0][0].paused).toBe(true);

    unsubscribe();
    await backend.setPaused(false);
    expect(listener).toHaveBeenCalledTimes(1);
  });
});
