import { createPinia, setActivePinia } from "pinia";
import { beforeEach, expect, it, vi } from "vitest";
import { useUiStore } from "./ui";

vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => {} });

beforeEach(() => setActivePinia(createPinia()));

it("goes back from the Git log to the settings page it was opened from, then on as before", () => {
  const ui = useUiStore();
  ui.show("changes");
  ui.openSettings("help");
  ui.jump("log");
  expect(ui.view).toBe("log");
  ui.goBack();
  expect([ui.view, ui.settingsSection]).toEqual(["settings", "help"]);
  expect(ui.canGoBack).toBe(false);
  ui.closeSettings();
  expect(ui.view).toBe("changes");
});

it("goes back one jump at a time, and nowhere after a tab was picked", () => {
  const ui = useUiStore();
  ui.show("queue");
  ui.jump("history");
  ui.jump("history");
  ui.jump("changes");
  ui.goBack();
  expect(ui.view).toBe("history");
  ui.goBack();
  expect([ui.view, ui.canGoBack]).toEqual(["queue", false]);
  ui.jump("log");
  ui.show("changes");
  expect(ui.canGoBack).toBe(false);
});

it("unsaved settings stay open, and leave no way back behind", () => {
  const ui = useUiStore();
  ui.show("history");
  ui.openSettings("accounts");
  ui.setSettingsDirty(true);
  ui.jump("log");
  expect([ui.view, ui.settingsBlocked]).toEqual(["settings", true]);
  ui.leaveSettings();
  expect([ui.view, ui.canGoBack]).toEqual(["history", false]);
});
