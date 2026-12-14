import { listen } from "@tauri-apps/api/event";
import { onBeforeUnmount, onMounted, watch } from "vue";
import type { RepoChange } from "@/api";
import { api } from "@/api";
import { useDialogsStore } from "@/stores/dialogs";
import { useGithubStore } from "@/stores/github";
import { useOperationsStore } from "@/stores/operations";
import { useRepoStore } from "@/stores/repo";
import { useReposStore } from "@/stores/repos";
import { useSettingsStore } from "@/stores/settings";

/** How often the quick check for remote changes runs while the window has focus. */
const CHECK_EVERY = 60_000;
/** Focusing the window again sooner than this does not ask the remote again. */
const FOCUS_CHECK_GAP = 15_000;

/**
 * Keeps the open repository current without a click:
 * - Local changes: a file watcher in the backend reports changes made in the IDE or a terminal;
 *   a ref change reloads everything, a file change only the changes. Focus still reloads, in case
 *   the watcher could not start.
 * - Remote changes: on focus and every minute a quick check asks each remote for its branch tips
 *   and fetches the ones that moved, so a pull request merged on GitHub shows up within seconds.
 *   Every `fetchMinutes` all remotes are fetched. 0 turns both off.
 *
 * Nothing runs while an action, an operation (rebase, merge...) or a dialog is under way; changes
 * reported meanwhile are applied once it ends.
 */
export function useAutoSync() {
  const dialogs = useDialogsStore();
  const github = useGithubStore();
  const operations = useOperationsStore();
  const repo = useRepoStore();
  const repos = useReposStore();
  const settings = useSettingsStore();

  /** Changes reported while the app was busy, applied when it is not. */
  let pending: { refs: boolean; worktree: boolean } | null = null;
  let lastCheck = 0;
  let lastFull = Date.now();

  const blocked = () => dialogs.isOpen || operations.busy || repo.loading || repo.fetching;

  function apply() {
    if (!pending || blocked()) return;
    const p = pending;
    pending = null;
    if (p.refs) void repo.refresh({ keepError: true });
    else if (p.worktree) void repo.refreshStatus();
  }

  function onChange(c: RepoChange) {
    if (c.repo !== repos.current?.path) return;
    pending = { refs: (pending?.refs ?? false) || c.refs, worktree: (pending?.worktree ?? false) || c.worktree };
    apply();
  }
  watch(blocked, (b) => !b && apply());

  /** The quick check, or with `full` a fetch of every remote; then PRs and checks if it moved. */
  async function checkRemote(full: boolean) {
    if (!repos.current || settings.values.fetchMinutes <= 0 || blocked() || repo.opBlocked) return;
    lastCheck = Date.now();
    if (full) lastFull = lastCheck;
    if (await repo.backgroundFetch(full)) void github.load();
  }

  function tick() {
    if (!document.hasFocus()) return;
    const minutes = settings.values.fetchMinutes;
    if (minutes > 0 && Date.now() - lastFull >= minutes * 60_000) void checkRemote(true);
    else void checkRemote(false);
  }

  function onFocus() {
    if (!repos.current || dialogs.isOpen || repo.loading) return;
    // Ask the remote first: the reload below counts as busy.
    if (Date.now() - lastCheck > FOCUS_CHECK_GAP) void checkRemote(false);
    if (settings.values.refreshOnFocus) {
      void repo.refresh({ keepError: true });
      if (settings.values.githubOnFocus) github.loadIfStale();
    }
  }

  // One watcher, on whichever repository is open.
  watch(
    () => repos.current?.path,
    (path) => {
      pending = null;
      lastFull = Date.now();
      if (!path) {
        api.unwatchRepo().catch(() => {});
        return;
      }
      api.watchRepo(path).catch((e) => console.debug("no file watcher; reloading on focus only", e));
    },
    { immediate: true },
  );

  let timer: ReturnType<typeof setInterval> | undefined;
  let unlisten: (() => void) | null = null;
  onMounted(async () => {
    window.addEventListener("focus", onFocus);
    timer = setInterval(tick, CHECK_EVERY);
    try {
      unlisten = await listen<RepoChange>("repo-changed", (e) => onChange(e.payload));
    } catch {
      // Not running in Tauri.
    }
  });
  onBeforeUnmount(() => {
    window.removeEventListener("focus", onFocus);
    clearInterval(timer);
    unlisten?.();
    api.unwatchRepo().catch(() => {});
  });
}
