import { computed, onBeforeUnmount, onMounted, reactive, ref } from "vue";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { CloneFolders, CloneProgress, MoreHistory, SizeEstimate } from "@/api";
import { api, errorText } from "@/api";
import { formatSize } from "@/cloneOptions";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { useRepoStore } from "@/stores/repo";
import { useReposStore } from "@/stores/repos";
import { useThisCloneStore } from "@/stores/thisClone";
import { dialogContext } from "../shared/dialogContext";

/** The same day a year earlier (as `cloning::year_before`). */
export function yearBefore(day: string): string {
  const rest = day.slice(4) === "-02-29" ? "-02-28" : day.slice(4);
  return `${String(Number(day.slice(0, 4)) - 1).padStart(4, "0")}${rest}`;
}

/**
 * Complete a clone that holds less than the whole repository, one part at a time: more history,
 * every file's contents, other folders, or every branch. Each shows its git commands first.
 */
function create(request: DialogRequest<"completeClone">) {
  const dialogs = useDialogsStore();
  const repos = useReposStore();
  const repo = useRepoStore();
  const clone = useThisCloneStore();
  const path = repos.current?.path ?? "";
  const action = request.action;
  const state = computed(() => clone.state);
  const remote = computed(() => state.value?.remote ?? "origin");

  const busy = ref(false);
  const error = ref<string | null>(null);
  const progress = ref<CloneProgress | null>(null);
  let unlisten: UnlistenFn | null = null;

  const more = ref<MoreHistory>("year");
  const estimate = ref<SizeEstimate | null>(null);
  const folders = ref<CloneFolders | null>(null);
  const picked = ref<string[]>([]);

  onMounted(async () => {
    try {
      if (action === "files") estimate.value = await api.cloneSize(path);
      if (action === "folders") {
        folders.value = await api.cloneFolders(path);
        picked.value = folders.value.chosen ?? folders.value.folders.map((f) => f.name);
      }
    } catch (e) {
      error.value = errorText(e);
    }
  });
  onBeforeUnmount(() => unlisten?.());

  /** The year option reaches back to this date. */
  const yearDate = computed(() => (state.value?.shallowSince ? yearBefore(state.value.shallowSince) : ""));

  /** "About 1.2 GB to download", from the forge's size less what the clone holds. */
  const sizeText = computed(() => {
    const e = estimate.value;
    if (!e) return t("dialogs.completeClone.files.estimating");
    if (e.full == null) return t("dialogs.completeClone.files.unknown", { local: formatSize(e.local) });
    return t("dialogs.completeClone.files.estimate", {
      size: formatSize(Math.max(0, e.full - e.local)),
      full: formatSize(e.full),
      local: formatSize(e.local),
    });
  });

  const commands = computed(() => {
    const r = remote.value;
    switch (action) {
      case "history":
        return [
          `git fetch --progress ${more.value === "all" ? "--unshallow" : more.value === "commits" || !yearDate.value ? "--deepen=1000" : `--shallow-since=${yearDate.value}`} ${r}`,
        ];
      case "files":
        return [`git config --unset remote.${r}.partialclonefilter`, `git fetch --progress --refetch ${r}`];
      case "branches":
        return [`git remote set-branches ${r} '*'`, `git fetch --progress ${r}`];
      case "folders":
        return [`git sparse-checkout set --cone ${picked.value.join(" ")}`.trim()];
    }
  });

  const close = () => {
    if (!busy.value) dialogs.close(request);
  };

  /** Runs the action (for folders: `list`, or every folder when null), then reloads. */
  async function run(list?: string[] | null) {
    if (busy.value) return;
    busy.value = true;
    error.value = null;
    progress.value = { phase: t("dialogs.clone.connecting"), percent: 0, overall: 0 };
    try {
      unlisten ??= await listen<CloneProgress>("clone-progress", (e) => (progress.value = e.payload));
      if (action === "folders") await api.setCloneFolders(path, list === undefined ? picked.value : list);
      else await api.completeClone(path, action, action === "history" ? more.value : undefined);
      dialogs.close(request);
      await clone.load();
      void repo.refresh();
    } catch (e) {
      const text = errorText(e);
      error.value = text === "Stopped." ? t("dialogs.completeClone.stopped") : text;
    } finally {
      progress.value = null;
      busy.value = false;
    }
  }

  const stop = () => void api.cancelClone();

  return reactive({ action, state, remote, busy, error, progress, more, yearDate, estimate, sizeText, folders, picked, commands, close, run, stop });
}

const context = dialogContext<ReturnType<typeof create>>("completeClone");
export const provideCompleteClone = (request: DialogRequest<"completeClone">) => context.provide(create(request));
export const useCompleteClone = context.use;
