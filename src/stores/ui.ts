import { defineStore } from "pinia";
import { ref, watch } from "vue";
import { oneOf, usePersisted } from "@/persisted";

export type MainView = "changes" | "history" | "queue" | "log";
export type View = MainView | "settings";
export type SettingsSection = "general" | "appearance" | "accessibility" | "branches" | "ide" | "accounts" | "updates" | "shortcuts" | "help" | "about";

/** The views the sidebar has tabs for, and the app opens on. */
const TAB_VIEWS = ["changes", "history", "queue"] as const;

/** Which view fills the main area, and Settings opening in its place. */
export const useUiStore = defineStore("ui", () => {
  // Settings and the Git log are not restored on start; the app opens on the last of Changes,
  // History or Queue.
  const lastView = usePersisted<MainView>("view", "history", oneOf<MainView>([...TAB_VIEWS]));
  const view = ref<View>(lastView.value);
  watch(view, (v) => {
    if ((TAB_VIEWS as readonly string[]).includes(v)) lastView.value = v as MainView;
  });

  /** History without the detail column (Ctrl+J), so the graph gets the width. */
  const detailHidden = usePersisted<boolean>("detail-hidden", false);

  /** The Git log, or back to the view before it. */
  function toggleLog() {
    show(view.value === "log" ? lastView.value : "log");
  }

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
    detailHidden,
    toggleLog,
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
