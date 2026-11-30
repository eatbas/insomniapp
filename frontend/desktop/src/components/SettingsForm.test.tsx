import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { screen, fireEvent, act } from "@testing-library/react";
import SettingsForm from "./SettingsForm";
import { makeStatus, renderWithTheme } from "../test/utils";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/app", () => ({ getVersion: vi.fn() }));

import { invoke } from "@tauri-apps/api/core";
import { getVersion } from "@tauri-apps/api/app";

const invokeMock = vi.mocked(invoke);
const getVersionMock = vi.mocked(getVersion);

function idleInput(): HTMLInputElement {
  return screen.getAllByRole("spinbutton")[0] as HTMLInputElement;
}

function intervalInput(): HTMLInputElement {
  return screen.getAllByRole("spinbutton")[1] as HTMLInputElement;
}

function nudgeSelect(): HTMLSelectElement {
  // Found by its accessible name: the control has no visible label, so this is
  // also the assertion that it stays reachable to a screen reader.
  return screen.getByRole("combobox", { name: "Nudge method" }) as HTMLSelectElement;
}

function startupCheckbox(): HTMLInputElement {
  // Found by its accessible name, which is longer than the visible "Startup".
  return screen.getByRole("checkbox", { name: "Launch at startup" }) as HTMLInputElement;
}

describe("SettingsForm", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    invokeMock.mockReset();
    invokeMock.mockResolvedValue(undefined);
    getVersionMock.mockReset();
    getVersionMock.mockResolvedValue("9.9.9");
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it("renders the app version once resolved", async () => {
    renderWithTheme(<SettingsForm status={makeStatus()} />);
    await act(async () => {});
    expect(screen.getByText("v9.9.9")).toBeInTheDocument();

    const subtleLabels = [...screen.getAllByText("s"), screen.getByText("v9.9.9")];
    expect(subtleLabels).toHaveLength(3);
    for (const label of subtleLabels) {
      expect(label).toHaveClass("text-gray-600");
    }
  });

  it("hides the version label when getVersion rejects", async () => {
    getVersionMock.mockRejectedValue(new Error("app plugin unavailable"));

    renderWithTheme(<SettingsForm status={makeStatus()} />);
    await act(async () => {});

    expect(screen.queryByText(/^v\d/)).not.toBeInTheDocument();
  });

  it("pushes a debounced update for a valid idle threshold", async () => {
    renderWithTheme(<SettingsForm status={makeStatus()} />);
    await act(async () => {});

    fireEvent.change(idleInput(), { target: { value: "45" } });
    expect(invokeMock).not.toHaveBeenCalledWith("update_settings", expect.anything());

    act(() => {
      vi.advanceTimersByTime(500);
    });

    expect(invokeMock).toHaveBeenCalledWith("update_settings", {
      settings: { idleThresholdSecs: 45 },
    });
  });

  it("pushes a debounced update for the simulation interval", async () => {
    renderWithTheme(<SettingsForm status={makeStatus()} />);
    await act(async () => {});

    fireEvent.change(intervalInput(), { target: { value: "20" } });
    act(() => {
      vi.advanceTimersByTime(500);
    });

    expect(invokeMock).toHaveBeenCalledWith("update_settings", {
      settings: { simulationIntervalSecs: 20 },
    });
  });

  it("ignores non-numeric input", async () => {
    renderWithTheme(<SettingsForm status={makeStatus()} />);
    await act(async () => {});

    fireEvent.change(idleInput(), { target: { value: "abc" } });
    act(() => {
      vi.advanceTimersByTime(500);
    });

    expect(invokeMock).not.toHaveBeenCalledWith("update_settings", expect.anything());
  });

  it("ignores values below the minimum", async () => {
    renderWithTheme(<SettingsForm status={makeStatus()} />);
    await act(async () => {});

    fireEvent.change(idleInput(), { target: { value: "0" } });
    act(() => {
      vi.advanceTimersByTime(500);
    });

    expect(invokeMock).not.toHaveBeenCalledWith("update_settings", expect.anything());
  });

  it("renders the nudge method the backend reports", async () => {
    renderWithTheme(<SettingsForm status={makeStatus({ nudgeMethod: "f15" })} />);
    await act(async () => {});

    expect(nudgeSelect().value).toBe("f15");
  });

  it("pushes a debounced update for the nudge method", async () => {
    renderWithTheme(<SettingsForm status={makeStatus()} />);
    await act(async () => {});

    fireEvent.change(nudgeSelect(), { target: { value: "f15" } });
    expect(invokeMock).not.toHaveBeenCalledWith("update_settings", expect.anything());

    act(() => {
      vi.advanceTimersByTime(500);
    });

    expect(invokeMock).toHaveBeenCalledWith("update_settings", {
      settings: { nudgeMethod: "f15" },
    });
  });

  it("renders correctly in light mode", async () => {
    renderWithTheme(<SettingsForm status={makeStatus()} />, "light");
    await act(async () => {});
    expect(screen.getByText("v9.9.9")).toBeInTheDocument();

    const subtleLabels = [...screen.getAllByText("s"), screen.getByText("v9.9.9")];
    expect(subtleLabels).toHaveLength(3);
    for (const label of subtleLabels) {
      expect(label).toHaveClass("text-gray-400");
    }
  });

  it("debounces rapid edits into a single update", async () => {
    renderWithTheme(<SettingsForm status={makeStatus()} />);
    await act(async () => {});

    fireEvent.change(idleInput(), { target: { value: "40" } });
    fireEvent.change(idleInput(), { target: { value: "55" } });
    act(() => {
      vi.advanceTimersByTime(500);
    });

    const updateCalls = invokeMock.mock.calls.filter(([cmd]) => cmd === "update_settings");
    expect(updateCalls).toHaveLength(1);
    expect(updateCalls[0][1]).toEqual({ settings: { idleThresholdSecs: 55 } });
  });

  it("cancels a pending update when unmounted before the debounce fires", async () => {
    const { unmount } = renderWithTheme(<SettingsForm status={makeStatus()} />);
    await act(async () => {});

    fireEvent.change(idleInput(), { target: { value: "45" } });
    unmount();

    act(() => {
      vi.advanceTimersByTime(500);
    });

    expect(invokeMock).not.toHaveBeenCalledWith("update_settings", expect.anything());
  });

  // Vitest fails the run on an unhandled rejection, so reaching the end of this
  // test is itself the assertion that `invoke` has a rejection handler.
  it("swallows a rejected update rather than leaving an unhandled promise", async () => {
    invokeMock.mockRejectedValue(new Error("command failed"));

    renderWithTheme(<SettingsForm status={makeStatus()} />);
    await act(async () => {});

    fireEvent.change(idleInput(), { target: { value: "45" } });
    await act(async () => {
      vi.advanceTimersByTime(500);
    });

    expect(invokeMock).toHaveBeenCalledWith("update_settings", {
      settings: { idleThresholdSecs: 45 },
    });
  });

  describe("launch at startup", () => {
    it("is checked when the backend reports a registration", async () => {
      renderWithTheme(<SettingsForm status={makeStatus({ launchAtStartup: true })} />);
      await act(async () => {});

      expect(startupCheckbox()).toBeChecked();
      expect(startupCheckbox()).toBeEnabled();
    });

    it("is unchecked when the backend reports no registration", async () => {
      renderWithTheme(<SettingsForm status={makeStatus({ launchAtStartup: false })} />);
      await act(async () => {});

      expect(startupCheckbox()).not.toBeChecked();
    });

    it("is not rendered where the backend reports it unsupported", async () => {
      renderWithTheme(<SettingsForm status={makeStatus({ launchAtStartup: null })} />);
      await act(async () => {});

      expect(
        screen.queryByRole("checkbox", { name: "Launch at startup" }),
      ).not.toBeInTheDocument();
      expect(screen.queryByText("Startup")).not.toBeInTheDocument();
    });

    it("sends the change immediately, without the debounce", async () => {
      renderWithTheme(<SettingsForm status={makeStatus({ launchAtStartup: true })} />);
      await act(async () => {});

      await act(async () => {
        fireEvent.click(startupCheckbox());
      });

      expect(invokeMock).toHaveBeenCalledWith("update_settings", {
        settings: { launchAtStartup: false },
      });
    });

    it("does not cancel a pending debounced interval edit", async () => {
      renderWithTheme(<SettingsForm status={makeStatus({ launchAtStartup: true })} />);
      await act(async () => {});

      fireEvent.change(idleInput(), { target: { value: "45" } });
      await act(async () => {
        fireEvent.click(startupCheckbox());
      });
      act(() => {
        vi.advanceTimersByTime(500);
      });

      const updateCalls = invokeMock.mock.calls.filter(([cmd]) => cmd === "update_settings");
      expect(updateCalls).toEqual([
        ["update_settings", { settings: { launchAtStartup: false } }],
        ["update_settings", { settings: { idleThresholdSecs: 45 } }],
      ]);
    });

    it("keeps the clicked value and stays disabled while the update is pending", async () => {
      let resolveUpdate: (value: unknown) => void = () => undefined;
      invokeMock.mockImplementation(
        () =>
          new Promise((resolve) => {
            resolveUpdate = resolve;
          }),
      );
      const { rerender } = renderWithTheme(
        <SettingsForm status={makeStatus({ launchAtStartup: true })} />,
      );
      await act(async () => {});
      const checkbox = startupCheckbox();

      fireEvent.click(checkbox);

      expect(checkbox).not.toBeChecked();
      expect(checkbox).toBeDisabled();
      expect(screen.getByText("Startup")).toHaveClass("peer-disabled:opacity-60");

      // An engine tick still carrying the old registration arrives while the
      // request is in flight. The same element must keep the click.
      rerender(<SettingsForm status={makeStatus({ launchAtStartup: true })} />);

      expect(startupCheckbox()).toBe(checkbox);
      expect(checkbox).not.toBeChecked();
      expect(checkbox).toBeDisabled();

      // The backend broadcasts the applied state before the command response.
      rerender(<SettingsForm status={makeStatus({ launchAtStartup: false })} />);
      await act(async () => {
        resolveUpdate(undefined);
      });

      expect(startupCheckbox()).toBe(checkbox);
      expect(checkbox).toBeEnabled();
      expect(checkbox).not.toBeChecked();
    });

    it("shows the backend state rather than the click once the update settles", async () => {
      // Simulates a failed OS change: the user unchecks the box, but the
      // registration is still in place, so the backend keeps reporting `true`.
      let resolveUpdate: (value: unknown) => void = () => undefined;
      invokeMock.mockImplementation(
        () =>
          new Promise((resolve) => {
            resolveUpdate = resolve;
          }),
      );
      const { rerender } = renderWithTheme(
        <SettingsForm status={makeStatus({ launchAtStartup: true })} />,
      );
      await act(async () => {});
      const checkbox = startupCheckbox();

      fireEvent.click(checkbox);
      rerender(<SettingsForm status={makeStatus({ launchAtStartup: true })} />);

      // Still pending: the click is shown, not the contradicting report.
      expect(startupCheckbox()).toBe(checkbox);
      expect(checkbox).not.toBeChecked();
      expect(checkbox).toBeDisabled();

      await act(async () => {
        resolveUpdate(undefined);
      });

      expect(startupCheckbox()).toBe(checkbox);
      expect(checkbox).toBeChecked();
      expect(checkbox).toBeEnabled();
    });

    // Vitest fails the run on an unhandled rejection, so reaching the end of
    // this test is itself the assertion that the rejection is handled.
    it("handles a rejected update and re-enables the checkbox", async () => {
      invokeMock.mockRejectedValue(new Error("command failed"));
      renderWithTheme(<SettingsForm status={makeStatus({ launchAtStartup: false })} />);
      await act(async () => {});

      await act(async () => {
        fireEvent.click(startupCheckbox());
      });

      expect(invokeMock).toHaveBeenCalledWith("update_settings", {
        settings: { launchAtStartup: true },
      });
      expect(startupCheckbox()).toBeEnabled();
      expect(startupCheckbox()).not.toBeChecked();
    });

    it("uses the dark colour scheme only in dark mode", async () => {
      const { unmount } = renderWithTheme(<SettingsForm status={makeStatus()} />);
      await act(async () => {});
      expect(startupCheckbox()).toHaveClass("scheme-dark");
      unmount();
      localStorage.clear();

      renderWithTheme(<SettingsForm status={makeStatus()} />, "light");
      await act(async () => {});
      expect(startupCheckbox()).not.toHaveClass("scheme-dark");
    });
  });
});
