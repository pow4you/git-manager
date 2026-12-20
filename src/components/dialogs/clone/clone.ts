import { computed, onBeforeUnmount, onMounted, reactive, ref, watch } from "vue";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import type { AddedRepo, CloneFolders, CloneProgress, Profile, RemoteHeads, RemoteRepo } from "@/api";
import { useAccountsVM } from "@/viewmodels/accounts";
import { api, errorText } from "@/api";
import { cloneUrlFor } from "@/cloneUrl";
import { cloneCommand, everything, formatSize, isEverything, toOptions } from "@/cloneOptions";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { useReposStore } from "@/stores/repos";
import { dialogContext } from "../shared/dialogContext";

/** Folder name for a URL: the last path segment without .git. */
const folderFor = (u: string) =>
  u
    .trim()
    .replace(/[\\/]+$/, "")
    .split(/[\\/:]/)
    .pop()
    ?.replace(/\.git$/, "") ?? "";

/** How long ago a repository was pushed to, from an ISO date. */
export function age(iso: string) {
  if (!iso) return "";
  const days = Math.floor((Date.now() - Date.parse(iso)) / 86400000);
  if (days < 1) return t("dialogs.clone.age.today");
  if (days < 30) return t("dialogs.clone.age.days", { n: days });
  if (days < 365) return t("dialogs.clone.age.months", { n: Math.floor(days / 30) });
  return t("dialogs.clone.age.years", { n: Math.floor(days / 365) });
}

/** Whether `p` is a full path: `C:\…`, `\\server\…` or `/…`. */
const isFullPath = (p: string) => /^([a-zA-Z]:[\\/]|[\\/])/.test(p);

/** The error of a clone stopped with the Stop button (`git::CANCELLED`). */
const STOPPED = "Stopped.";

/**
 * Clone: from the signed-in accounts' repository lists or from a pasted URL, into a folder, with
 * options for big repositories (M27), progress, and a folders step for a clone of picked folders.
 */
function create(request: DialogRequest<"clone">) {
  const dialogs = useDialogsStore();
  const repoList = useReposStore();

  const tab = ref<"github" | "url">("github");
  const parent = ref(repoList.defaultParent);
  /** What is wrong with the folder to clone into, shown under it. */
  const parentProblem = ref<string | null>(null);
  watch(parent, () => (parentProblem.value = null));
  const folder = ref("");
  const url = ref("");
  /** What is cloned for the pasted URL: a repository page's address becomes its clone URL. */
  const cloneUrl = computed(() => cloneUrlFor(url.value));
  const login = ref("");
  const profiles = ref<Profile[]>([]);
  const accounts = computed(() => [...new Set(profiles.value.map((p) => p.login).filter(Boolean))]);

  const repos = ref<RemoteRepo[]>([]);
  const listErrors = ref<string[]>([]);
  const loading = ref(false);
  const query = ref("");
  const selected = ref<RemoteRepo | null>(null);

  const busy = ref(false);
  const progress = ref<CloneProgress | null>(null);
  const error = ref<string | null>(null);
  let unlisten: UnlistenFn | null = null;

  // Options: folded, with a one-line summary.
  const choices = reactive(everything());
  const optionsOpen = ref(false);
  const options = computed(() => toOptions(choices));
  const summary = computed(() => {
    const parts: string[] = [];
    if (choices.history === "depth") parts.push(t("dialogs.clone.summary.depth", Math.max(1, Math.floor(choices.depth) || 1)));
    if (choices.history === "since") parts.push(t("dialogs.clone.summary.since", { date: choices.since }));
    if (choices.files === "needed") parts.push(t("dialogs.clone.summary.files"));
    if (options.value.branch) parts.push(t("dialogs.clone.summary.branch", { branch: options.value.branch }));
    if (choices.folders === "pick") parts.push(t("dialogs.clone.summary.folders"));
    if (choices.submodules) parts.push(t("dialogs.clone.summary.submodules"));
    return isEverything(options.value) && !choices.submodules ? t("dialogs.clone.summary.everything") : parts.join(" · ");
  });
  /** About what a full clone downloads, when the forge said. */
  const fullSize = computed(() => (tab.value === "github" && selected.value?.size ? formatSize(selected.value.size) : ""));

  // Branches: listed from the remote (`git ls-remote`) once One branch is picked.
  const heads = ref<RemoteHeads | null>(null);
  const headsFor = ref("");
  const headsLoading = ref(false);
  const headsError = ref<string | null>(null);

  // The folders step, after a clone of picked folders.
  const step = ref<"source" | "folders">("source");
  const added = ref<AddedRepo | null>(null);
  const folders = ref<CloneFolders | null>(null);
  const picked = ref<string[]>([]);

  onMounted(async () => {
    if (!parent.value) parent.value = await repoList.suggestedParent();
    try {
      profiles.value = await useAccountsVM().listProfiles();
      login.value = accounts.value[0] ?? "";
    } catch (e) {
      error.value = errorText(e);
    }
    if (!accounts.value.length) {
      tab.value = "url";
      return;
    }
    loading.value = true;
    try {
      const list = await api.remoteRepos();
      repos.value = list.repos;
      listErrors.value = list.errors;
    } catch (e) {
      listErrors.value = [errorText(e)];
    } finally {
      loading.value = false;
    }
  });
  onBeforeUnmount(() => unlisten?.());

  const filtered = computed(() => {
    const q = query.value.trim().toLowerCase();
    const list = q
      ? repos.value.filter((r) => r.fullName.toLowerCase().includes(q) || r.description.toLowerCase().includes(q))
      : repos.value;
    return list.slice(0, 200);
  });

  function pick(r: RemoteRepo) {
    selected.value = r;
    folder.value = r.fullName.split("/").pop() ?? "";
  }

  // Typing a URL suggests the folder until the folder is edited by hand.
  let autoFolder = "";
  watch(url, (u) => {
    if (tab.value !== "url") return;
    if (!folder.value || folder.value === autoFolder) folder.value = autoFolder = folderFor(cloneUrlFor(u));
  });

  async function loadHeads() {
    const s = source.value;
    if (choices.branches !== "one" || !s || headsFor.value === s.url) return;
    headsFor.value = s.url;
    headsLoading.value = true;
    headsError.value = null;
    try {
      const h = await api.remoteHeads(s.url, s.login);
      if (headsFor.value !== s.url) return;
      heads.value = h;
      if (!h.branches.includes(choices.branch)) choices.branch = h.default ?? h.branches[0] ?? "";
    } catch (e) {
      if (headsFor.value === s.url) {
        heads.value = null;
        headsError.value = errorText(e);
      }
    } finally {
      if (headsFor.value === s.url) headsLoading.value = false;
    }
  }

  const source = computed(() =>
    tab.value === "github"
      ? selected.value && { url: selected.value.cloneUrl, login: selected.value.account }
      : cloneUrl.value && { url: cloneUrl.value, login: login.value || null },
  );
  watch([() => choices.branches, () => source.value && source.value.url], () => void loadHeads());

  const command = computed(() => (source.value ? cloneCommand(source.value.url, folder.value.trim(), options.value) : ""));

  const sep = computed(() => (parent.value.includes("\\") ? "\\" : "/"));
  const target = computed(() => `${parent.value.replace(/[\\/]+$/, "")}${sep.value}${folder.value.trim()}`);

  async function listenProgress() {
    unlisten ??= await listen<CloneProgress>("clone-progress", (e) => (progress.value = e.payload));
  }

  /** Whether the folder to clone into is usable; asks for one when there is none. */
  async function checkParent() {
    if (!parent.value.trim()) {
      const picked = await openDialog({ directory: true, title: t("dialogs.clone.pickerTitle") });
      if (typeof picked === "string") parent.value = picked;
      else {
        parentProblem.value = t("dialogs.clone.chooseFolder");
        return false;
      }
    }
    if (!isFullPath(parent.value.trim())) {
      parentProblem.value = t("dialogs.clone.notFullPath");
      return false;
    }
    return true;
  }

  async function submit() {
    const s = source.value;
    if (busy.value || !s) return;
    if (!(await checkParent())) return;
    busy.value = true;
    error.value = null;
    progress.value = { phase: t("dialogs.clone.connecting"), percent: 0, overall: 0 };
    try {
      await listenProgress();
      added.value = await api.cloneRepo(s.url, parent.value, folder.value, s.login, options.value);
      progress.value = null;
      if (options.value.sparse) await openFolders();
      else await finish();
    } catch (e) {
      const text = errorText(e);
      error.value = text === STOPPED ? t("dialogs.clone.stopped") : text;
      progress.value = null;
    } finally {
      busy.value = false;
    }
  }

  /** The folders step: top-level folders with their file counts. */
  async function openFolders() {
    step.value = "folders";
    try {
      folders.value = await api.cloneFolders(added.value!.entry.path);
    } catch (e) {
      error.value = errorText(e);
    }
  }

  /** Check out the picked folders, or every folder (null), then open the clone. */
  async function checkOut(list: string[] | null) {
    if (busy.value || !added.value) return;
    busy.value = true;
    error.value = null;
    progress.value = { phase: "Updating files", percent: 0, overall: 0 };
    try {
      await listenProgress();
      await api.setCloneFolders(added.value.entry.path, list);
      await finish();
    } catch (e) {
      const text = errorText(e);
      error.value = text === STOPPED ? t("dialogs.clone.stoppedFolders") : text;
    } finally {
      progress.value = null;
      busy.value = false;
    }
  }

  /** Close and open the clone. */
  async function finish() {
    dialogs.close(request);
    if (added.value) await repoList.created(added.value, "cloned");
  }

  /** Closing during the folders step keeps the clone as it is (top-level files) and opens it. */
  function close() {
    if (busy.value) return;
    if (step.value === "folders") void finish();
    else dialogs.close(request);
  }

  /** Stop the clone (its folder is removed) or the checkout of folders. */
  function stop() {
    void api.cancelClone();
  }

  return reactive({
    tab,
    parent,
    parentProblem,
    folder,
    url,
    cloneUrl,
    login,
    accounts,
    listErrors,
    loading,
    query,
    selected,
    busy,
    progress,
    error,
    filtered,
    source,
    target,
    pick,
    close,
    submit,
    choices,
    optionsOpen,
    options,
    summary,
    fullSize,
    heads,
    headsLoading,
    headsError,
    command,
    step,
    added,
    folders,
    picked,
    checkOut,
    stop,
  });
}

const context = dialogContext<ReturnType<typeof create>>("clone");
export const provideClone = (request: DialogRequest<"clone">) => context.provide(create(request));
export const useClone = context.use;
