import { onBeforeUnmount, onMounted } from "vue";
import { useDialogsStore } from "@/stores/dialogs";
import { useGithubStore } from "@/stores/github";
import { useRepoStore } from "@/stores/repo";
import { useSettingsStore } from "@/stores/settings";

/** Picks up changes made in the IDE or the terminal when the window regains focus. */
export function useRefreshOnFocus() {
  const dialogs = useDialogsStore();
  const github = useGithubStore();
  const repo = useRepoStore();
  const settings = useSettingsStore();

  function onFocus() {
    if (dialogs.isOpen || repo.loading || !settings.values.refreshOnFocus) return;
    void repo.refresh();
    if (settings.values.githubOnFocus) github.loadIfStale();
  }
  onMounted(() => window.addEventListener("focus", onFocus));
  onBeforeUnmount(() => window.removeEventListener("focus", onFocus));
}
