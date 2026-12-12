import { defineStore } from "pinia";
import { ref, watch } from "vue";
import { oneOf, usePersisted } from "@/persisted";

export type MainView = "changes" | "history" | "queue";
export type View = MainView | "settings";
export type SettingsSection = "general" | "branches" | "ide" | "accounts" | "about";

/** Which view fills the main area, and Settings opening in its place. */
export const useUiStore = defineStore("ui", () => {
  // Settings is not restored on start; the app opens on the last of Changes, History or Queue.
  const lastView = usePersisted<MainView>("view", "history", oneOf(["changes", "history", "queue"]));
  const view = ref<View>(lastView.value);
  watch(view, (v) => {
    if (v !== "settings") lastView.value = v;
  });

  // Settings opens in place of the main panes and closes again from the toolbar button, Escape,
  // or a click anywhere outside it. Unsaved edits block closing until saved or discarded.
  const previousView = ref<MainView>("history");
  const settingsSection = ref<SettingsSection>("general");
  const settingsDirty = ref(false);
  const settingsBlocked = ref(false);

  function show(next: MainView) {
    if (view.value === "settings" && !closeSettings()) return;
    view.value = next;
  }

  function openSettings(section: SettingsSection = settingsSection.value) {
    settingsSection.value = section;
    if (view.value !== "settings") previousView.value = view.value;
    view.value = "settings";
  }

  /** Returns false when unsaved edits keep Settings open. */
  function closeSettings(): boolean {
    if (view.value !== "settings") return true;
    if (settingsDirty.value) {
      settingsBlocked.value = true;
      return false;
    }
    settingsBlocked.value = false;
    view.value = previousView.value;
    return true;
  }

  function toggleSettings() {
    if (view.value === "settings") closeSettings();
    else openSettings();
  }

  /** Leaves Settings, dropping unsaved edits. */
  function leaveSettings() {
    settingsDirty.value = false;
    closeSettings();
  }

  function setSettingsDirty(dirty: boolean) {
    settingsDirty.value = dirty;
    if (!dirty) settingsBlocked.value = false;
  }

  /** Bumped to put the cursor in the commit summary (the Commit action); the field watches it. */
  const commitFocus = ref(0);

  /** Shows Changes with the cursor in the commit summary. */
  function startCommit() {
    show("changes");
    if (view.value === "changes") commitFocus.value++;
  }

  return {
    view,
    commitFocus,
    startCommit,
    previousView,
    settingsSection,
    settingsDirty,
    settingsBlocked,
    show,
    openSettings,
    closeSettings,
    toggleSettings,
    leaveSettings,
    setSettingsDirty,
  };
});
