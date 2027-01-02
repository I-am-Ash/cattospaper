import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import App from "./App";
import type { Backend } from "./lib/backend";
import { MockBackend } from "./lib/mockBackend";

async function renderApp(backend: Backend = new MockBackend()) {
  const user = userEvent.setup();
  render(<App backend={backend} />);
  await screen.findByRole("heading", { name: "Displays", level: 1 });
  return { backend, user };
}

function engineRegion() {
  return screen.getByRole("region", { name: "Engine status" });
}

function displayButtons() {
  return screen.getAllByRole("button", { name: /^Display \d+:/ });
}

describe("Cattos Paper settings UI (mock backend)", () => {
  it("renders every mock display with the primary selected and playing", async () => {
    await renderApp();

    expect(displayButtons()).toHaveLength(3);
    expect(screen.getByRole("button", { name: /^Display 1: Built-in Display/ })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
    expect(screen.getByRole("button", { name: /^Display 2: Studio 27″/ })).toHaveAttribute(
      "aria-pressed",
      "false",
    );

    const sidebar = engineRegion();
    expect(within(sidebar).getByText("Playing")).toBeInTheDocument();
    expect(within(sidebar).getByText("1 of 3 displays lit up.")).toBeInTheDocument();
    expect(within(sidebar).getByText("8.3 MB")).toBeInTheDocument();
    expect(within(sidebar).getByText("Mock estimate")).toBeInTheDocument();
    expect(screen.getByRole("group", { name: "Mock display controls" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Detect" })).not.toBeInTheDocument();

    expect(screen.getByRole("heading", { name: "Built-in Display", level: 2 })).toBeInTheDocument();
    expect(screen.getByTitle("C:\\Wallpapers\\misty-pines.mp4")).toHaveTextContent(
      "misty-pines.mp4",
    );
    expect(screen.getByRole("radio", { name: "Cover" })).toBeChecked();
    expect(screen.getByRole("radio", { name: "Contain" })).not.toBeChecked();
    expect(screen.getByRole("button", { name: "Replace video" })).toBeEnabled();
    expect(screen.getByText("Preview mode")).toBeInTheDocument();
  });

  it("toggles Windows startup without changing wallpaper assignments", async () => {
    const { backend, user } = await renderApp();
    const startup = screen.getByRole("checkbox", { name: "Start with Windows" });
    expect(startup).not.toBeChecked();
    const before = await backend.getSnapshot();
    await user.click(startup);
    await waitFor(() => expect(startup).toBeChecked());
    expect((await backend.getSnapshot()).assignments).toEqual(before.assignments);
    await user.click(startup);
    await waitFor(() => expect(startup).not.toBeChecked());
  });

  it("reports startup registration errors without enabling the checkbox", async () => {
    const backend = new MockBackend();
    vi.spyOn(backend, "setStartupEnabled").mockRejectedValueOnce(new Error("Registry access denied"));
    const { user } = await renderApp(backend);
    const startup = screen.getByRole("checkbox", { name: "Start with Windows" });
    await user.click(startup);
    expect(await screen.findByRole("alert")).toHaveTextContent("Registry access denied");
    expect(startup).not.toBeChecked();
  });

  it("switches the inspector when another display is selected", async () => {
    const { user } = await renderApp();

    await user.click(screen.getByRole("button", { name: /^Display 2: Studio 27″/ }));

    expect(screen.getByRole("heading", { name: "Studio 27″", level: 2 })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /^Display 2: Studio 27″/ })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
    expect(screen.getByRole("button", { name: /^Display 1: Built-in Display/ })).toHaveAttribute(
      "aria-pressed",
      "false",
    );
    expect(screen.getByText("No video selected")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Choose video" })).toBeEnabled();
    expect(screen.getByRole("radio", { name: "Cover" })).toBeDisabled();
    expect(screen.getByText(/Extended display/)).toBeInTheDocument();
  });

  it("assigns a picked video, changes fit and clears it again", async () => {
    const backend = new MockBackend();
    const pickVideo = vi
      .spyOn(backend, "pickVideo")
      .mockResolvedValueOnce("D:\\Clips\\ocean-loop.mp4");
    const { user } = await renderApp(backend);

    await user.click(screen.getByRole("button", { name: /^Display 2: Studio 27″/ }));
    await user.click(screen.getByRole("button", { name: "Choose video" }));

    expect(pickVideo).toHaveBeenCalledTimes(1);
    expect(await screen.findByTitle("D:\\Clips\\ocean-loop.mp4")).toHaveTextContent(
      "ocean-loop.mp4",
    );
    expect(
      await screen.findByRole("button", {
        name: /^Display 2: Studio 27″.*Playing ocean-loop\.mp4/,
      }),
    ).toBeInTheDocument();
    expect(
      within(engineRegion()).getByText("2 of 3 displays lit up."),
    ).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Replace video" })).toBeInTheDocument();

    const cover = screen.getByRole("radio", { name: "Cover" });
    const contain = screen.getByRole("radio", { name: "Contain" });
    expect(cover).toBeEnabled();
    expect(cover).toBeChecked();

    await user.click(contain);
    await waitFor(() => expect(contain).toBeChecked());
    expect(cover).not.toBeChecked();
    expect(screen.getByText(/black bars/i)).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Remove" }));
    expect(await screen.findByText("No video selected")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Choose video" })).toBeInTheDocument();
    expect(screen.getByRole("radio", { name: "Contain" })).toBeDisabled();
    expect(
      within(engineRegion()).getByText("1 of 3 displays lit up."),
    ).toBeInTheDocument();
  });

  it("keeps the current state when the video picker is cancelled", async () => {
    const backend = new MockBackend();
    vi.spyOn(backend, "pickVideo").mockResolvedValueOnce(null);
    const { user } = await renderApp(backend);

    await user.click(screen.getByRole("button", { name: "Replace video" }));
    await waitFor(() => expect(screen.getByRole("button", { name: "Replace video" })).toBeEnabled());
    expect(screen.getByTitle("C:\\Wallpapers\\misty-pines.mp4")).toBeInTheDocument();
    expect(screen.getByText("Playing", { selector: "strong" })).toBeInTheDocument();
  });

  it("adds and removes mock displays while keeping a valid selection", async () => {
    const { user } = await renderApp();

    await user.click(screen.getByRole("button", { name: "Add mock display" }));
    const added = await screen.findByRole("button", { name: /^Display 4: Mock Display 4/ });
    expect(displayButtons()).toHaveLength(4);

    await user.click(added);
    expect(screen.getByRole("heading", { name: "Mock Display 4", level: 2 })).toBeInTheDocument();
    expect(screen.getByText("Preview mode decodes video in your browser.", { exact: false })).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Remove mock display" }));
    await waitFor(() => expect(displayButtons()).toHaveLength(3));
    expect(screen.getByRole("heading", { name: "Built-in Display", level: 2 })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /^Display 1: Built-in Display/ })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
  });

  it("pauses and resumes globally from the sidebar", async () => {
    const { user } = await renderApp();

    await user.click(screen.getByRole("button", { name: "Pause playback" }));

    const resume = await screen.findByRole("button", { name: "Resume playback" });
    expect(resume).toHaveAttribute("aria-pressed", "true");
    const sidebar = engineRegion();
    expect(within(sidebar).getByText("Paused")).toBeInTheDocument();
    expect(within(sidebar).getByText("Wallpapers hold their current frame.")).toBeInTheDocument();
    expect(
      screen.getByRole("button", { name: /^Display 1: Built-in Display.*Paused misty-pines\.mp4/ }),
    ).toBeInTheDocument();
    expect(screen.getByText("Paused on frame")).toBeInTheDocument();

    await user.click(resume);
    expect(await screen.findByRole("button", { name: "Pause playback" })).toBeInTheDocument();
    expect(within(engineRegion()).getByText("Playing")).toBeInTheDocument();
  });

  it("shows the fullscreen auto-pause banner when the engine is holding playback", async () => {
    const backend = new MockBackend();
    const base = await backend.getSnapshot();
    vi.spyOn(backend, "getSnapshot").mockResolvedValue({
      ...base,
      engine: { ...base.engine, autoPausedDisplay: base.monitors[0].id },
    });

    render(<App backend={backend} />);

    const banner = await screen.findByRole("status");
    expect(banner).toHaveTextContent("Fullscreen app in focus.");
    expect(banner).toHaveTextContent("resume automatically");
    const sidebar = engineRegion();
    expect(within(sidebar).getByText("Paused for fullscreen")).toBeInTheDocument();
    expect(within(sidebar).getByRole("button", { name: "Pause playback" })).toBeInTheDocument();
    expect(
      screen.getByRole("button", { name: /^Display 1: Built-in Display.*Paused misty-pines\.mp4/ }),
    ).toBeInTheDocument();
  });

  it("surfaces playback errors returned by the engine and marks the display", async () => {
    const backend = new MockBackend();
    const base = await backend.getSnapshot();
    vi.spyOn(backend, "getSnapshot").mockResolvedValue({
      ...base,
      engine: {
        ...base.engine,
        errors: { "mock-builtin": "Unsupported video stream. Try an MP4 (H.264) file." },
      },
    });

    render(<App backend={backend} />);

    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent("Unsupported video stream. Try an MP4 (H.264) file.");
    expect(screen.getByText("Playback issue")).toBeInTheDocument();
    expect(
      screen.getByRole("button", { name: /^Display 1: Built-in Display.*Error misty-pines\.mp4/ }),
    ).toBeInTheDocument();
  });

  it("shows a dismissible toast when an action fails", async () => {
    const backend = new MockBackend();
    vi.spyOn(backend, "addMockDisplay").mockRejectedValueOnce(new Error("Explorer is restarting"));
    const { user } = await renderApp(backend);

    await user.click(screen.getByRole("button", { name: "Add mock display" }));
    const toast = await screen.findByRole("alert");
    expect(toast).toHaveTextContent("Explorer is restarting");
    expect(displayButtons()).toHaveLength(3);

    await user.click(within(toast).getByRole("button", { name: "Dismiss error" }));
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it("shows a retry screen when the backend cannot be reached on startup", async () => {
    const backend = new MockBackend();
    const real = await backend.getSnapshot();
    vi.spyOn(backend, "getSnapshot")
      .mockRejectedValueOnce(new Error("Engine not started"))
      .mockResolvedValue(real);
    const user = userEvent.setup();

    render(<App backend={backend} />);

    expect(
      await screen.findByRole("heading", { name: "Couldn’t reach the engine" }),
    ).toBeInTheDocument();
    expect(screen.getByText("Engine not started")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Try again" }));
    expect(await screen.findByRole("heading", { name: "Displays", level: 1 })).toBeInTheDocument();
    expect(displayButtons()).toHaveLength(3);
  });

  it("shows Detect in native mode and refreshes displays and resolutions from the backend", async () => {
    const base = await new MockBackend().getSnapshot();
    const detected = {
      ...base,
      monitors: base.monitors.map((monitor) =>
        monitor.id === "mock-studio" ? { ...monitor, width: 3840, height: 2160 } : monitor,
      ),
      engine: { ...base.engine, workingSetMb: 24.6 },
    };
    const detectDisplays = vi.fn(async () => detected);
    const native: Backend = {
      mode: "tauri",
      getSnapshot: async () => base,
      subscribe: () => () => {},
      pickVideo: async () => null,
      assignVideo: async () => base,
      clearVideo: async () => base,
      setFit: async () => base,
      setPaused: async () => base,
      setPetMode: async () => base,
      setStartupEnabled: async () => base,
      detectDisplays,
    };
    const { user } = await renderApp(native);

    expect(screen.getByRole("button", { name: "Detect" })).toBeInTheDocument();
    expect(screen.queryByRole("group", { name: "Mock display controls" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /mock display/i })).not.toBeInTheDocument();
    expect(within(engineRegion()).getByText("Working set")).toBeInTheDocument();
    expect(within(engineRegion()).queryByText("Mock estimate")).not.toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Detect" }));
    await waitFor(() => expect(detectDisplays).toHaveBeenCalledTimes(1));
    expect(
      await screen.findByRole("button", { name: /^Display 2: Studio 27″.*3840 by 2160/ }),
    ).toBeInTheDocument();
    expect(within(engineRegion()).getByText("24.6 MB")).toBeInTheDocument();
  });

  it("follows snapshots pushed from outside the UI, such as the tray menu", async () => {
    const { backend } = await renderApp();

    // The tray toggles the same command the sidebar uses; simulate its push.
    await backend.setPaused(true);

    expect(await screen.findByRole("button", { name: "Resume playback" })).toBeInTheDocument();
    expect(within(engineRegion()).getByText("Paused")).toBeInTheDocument();
  });

  it("switches desktop pet mode between Off, Cat, and Dog", async () => {
    const { backend, user } = await renderApp();
    expect(screen.getByRole("radio", { name: "Off" })).toBeChecked();

    await user.click(screen.getByRole("radio", { name: "Cat" }));
    await waitFor(() => expect(screen.getByRole("radio", { name: "Cat" })).toBeChecked());
    expect((await backend.getSnapshot()).petMode).toBe("cat");

    await user.click(screen.getByRole("radio", { name: "Dog" }));
    await waitFor(() => expect(screen.getByRole("radio", { name: "Dog" })).toBeChecked());
    expect((await backend.getSnapshot()).petMode).toBe("dog");

    await user.click(screen.getByRole("radio", { name: "Off" }));
    await waitFor(() => expect(screen.getByRole("radio", { name: "Off" })).toBeChecked());
    expect((await backend.getSnapshot()).petMode).toBe("off");
  });
});
