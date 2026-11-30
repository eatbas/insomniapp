import { render } from "@testing-library/react";
import type { ReactElement } from "react";
import { ThemeProvider } from "../contexts/ThemeContext";
import type { AppStatus } from "../types";

type Theme = "dark" | "light";

// Builds a fully-populated AppStatus, letting each test override only the
// fields relevant to the behaviour under test.
export function makeStatus(overrides: Partial<AppStatus> = {}): AppStatus {
  return {
    enabled: true,
    isIdle: false,
    idleSeconds: 0,
    isSessionLocked: false,
    isDisplayOff: false,
    isSimulating: false,
    idleThresholdSecs: 30,
    simulationIntervalSecs: 15,
    nudgeMethod: "mouseNudge",
    launchAtStartup: true,
    ...overrides,
  };
}

// Renders a subtree inside the real ThemeProvider. The provider reads the
// initial theme from localStorage exactly once, so seeding storage before the
// render lets a test choose dark or light mode deterministically.
//
// The provider is passed as Testing Library's `wrapper`, so `rerender` keeps
// it around the new element. Wrapping `ui` directly would make a bare
// `rerender(<Component />)` replace the provider at the root, remounting the
// component and discarding its state.
export function renderWithTheme(ui: ReactElement, theme: Theme = "dark") {
  localStorage.setItem("insomniapp-theme", theme);
  return render(ui, { wrapper: ThemeProvider });
}
