// View-model: repositories. The list, opening one, adding, removing, new, clone, This clone and
// publish. Reads the repos and this-clone stores first, asks the backend (`@/gateway/repositories`)
// when it has to, and writes what comes back into them. Views read this, never the stores.
import { defineStore } from "pinia";
import { computed, watch } from "vue";
import { errorText } from "@/format";
import { platformApi } from "@/gateway/platform";
import type {
  AddedRepo,
  CloneAction,
  CloneOptions,
  MoreHistory,
  Publish,
  RepoEntry,
} from "@/gateway/repositories";
import { repositoriesApi, repositoriesEvents } from "@/gateway/repositories";
import { t } from "@/i18n";
import { useFileDropStore } from "@/stores/fileDrop";
import { useNoticesStore } from "@/stores/notices";
import { useRepoStore } from "@/stores/repo";
import { useReposStore } from "@/stores/repos";
import { useThisCloneStore } from "@/stores/thisClone";
import { useAppVM } from "./app";
import { useForgeVM } from "./forge";
import { useHistoryVM } from "./history";
import { repoPicker } from "./repoPicker";
import { useSyncVM } from "./sync";
import { phaseOf } from "@/cloneOptions";
import { useWorkVM } from "./work";

export const useRepositoriesVM = defineStore("repositoriesVM", () => {
  const repos = useReposStore();
  const clone = useThisCloneStore();
  const repo = useRepoStore();
  const notices = useNoticesStore();

  const list = computed(() => repos.list);
  const current = computed(() => repos.current);
  const defaultParent = computed(() => repos.defaultParent);
  const isCurrent = (r: RepoEntry) => r.path === repos.current?.path;
  /** The open repository's path, or "" when none is open. */
  const path = () => repos.current?.path ?? "";

  /**
   * Where new repositories and clones go when nothing says: next to the open one, else
   * Documents/GitHub, where GitHub Desktop puts them (created on the first clone).
   */
  async function suggestedParent(): Promise<string> {
    if (repos.defaultParent) return repos.defaultParent;
    try {
      return await platformApi.inDocuments("GitHub");
    } catch {
      return "";
    }
  }

  /** Loads the list; returns the repository (or opened worktree) to open first. Throws. */
  async function load(): Promise<RepoEntry | null> {
    repos.list = await repositoriesApi.listRepos();
    const last = repos.lastPath;
    return repos.list.find((r) => r.path === last) ?? repos.worktrees.find((w) => w.path === last) ?? repos.list[0] ?? null;
  }

  function setCurrent(r: RepoEntry | null) {
    repos.current = r;
    repos.lastPath = r?.path ?? null;
  }

  /** A worktree opened from the sidebar: reopened on start like a repository. */
  function rememberWorktree(entry: RepoEntry) {
    repos.worktrees = [entry, ...repos.worktrees.filter((w) => w.path !== entry.path)].slice(0, 20);
  }

  /** Opens a repository (or none) and loads it. Other groups are reached here, not at setup,
   * because they read the repos store. */
  async function open(r: RepoEntry | null) {
    const forge = useForgeVM();
    const history = useHistoryVM();
    setCurrent(r);
    useSyncVM().reset();
    forge.reset();
    history.reset();
    notices.clear();
    // Until these groups have their view-models, this goes straight to their stores.
    // What the last run saw shows at once; git checks it in the background.
    await useWorkVM().during("open", () => useSyncVM().refresh({ saved: true }));
    history.scrollToTop();
    void forge.load();
    void useAppVM().loadIdeName();
  }

  /**
   * Adds folders (picked, or dropped from Explorer). Returns the last one that is a repository,
   * and what went wrong with the others.
   */
  async function addFolders(folders: string[]): Promise<{ added: RepoEntry | null; problems: string[] }> {
    const problems: string[] = [];
    let added: RepoEntry | null = null;
    for (const folder of folders) {
      try {
        repos.list = await repositoriesApi.addRepo(folder);
        // The folder may be inside the repo; the longest matching repo path is the one added.
        const picked = folder.replace(/\\/g, "/").toLowerCase();
        added =
          repos.list
            .filter((r) => picked.startsWith(r.path.toLowerCase()))
            .sort((a, b) => b.path.length - a.path.length)[0] ?? added;
      } catch (e) {
        problems.push(errorText(e));
      }
    }
    return { added, problems };
  }

  /** Adds folders and opens the last one that is a repository. */
  async function addAndOpen(folders: string[]) {
    const { added, problems } = await addFolders(folders);
    if (added) await open(added);
    if (problems.length) notices.fail(problems.join("\n"));
    else notices.clearError();
  }

  /** "Add existing": pick a folder and open it. */
  async function addExisting() {
    const folder = await platformApi.pickFolder(t("repos.addDialogTitle"));
    if (folder) await addAndOpen([folder]);
  }

  const drops = useFileDropStore();
  /** A folder dragged over the window would be added when dropped. */
  const folderOver = computed(() => drops.over && drops.forRepositories);
  /** Hands what is dropped on the window to the dialog that takes files; without a dialog, folders
   * are added and opened. Resolves to the function that stops listening. */
  const followDrops = () =>
    platformApi.onDrop(
      (yes) => (drops.over = yes),
      (paths) => {
        if (drops.taker) drops.taker.add(paths);
        else if (drops.forRepositories) void addAndOpen(paths);
      },
    );

  async function remove(r: RepoEntry) {
    try {
      repos.list = await repositoriesApi.removeRepo(r.path);
      repos.favourites = repos.favourites.filter((p) => p !== r.path);
      if (repos.current?.path === r.path) await open(repos.list[0] ?? null);
    } catch (e) {
      notices.fail(e);
    }
  }

  /** The new repository or clone dialog made one: open it. */
  async function created(added: AddedRepo, how: "created" | "cloned") {
    repos.list = added.repos;
    await open(added.entry);
    const key = how === "created" ? "operations.repoCreated" : "operations.repoCloned";
    notices.say(t(key, { name: added.entry.name, path: added.entry.path }));
  }

  // ── New repository ──

  const gitignoreTemplates = () => repositoriesApi.gitignoreTemplates();

  /** Makes the repository and opens it; `afterCreate` (closing the dialog) runs before it opens. */
  async function createRepo(parent: string, name: string, gitignore: string | null, readme: boolean, profile: string | null, afterCreate: () => void) {
    const added = await repositoriesApi.createRepo(parent, name, gitignore, readme, profile);
    afterCreate();
    await created(added, "created");
  }

  // ── Clone ──

  const remoteRepos = () => repositoriesApi.remoteRepos();
  const remoteHeads = (url: string, login: string | null) => repositoriesApi.remoteHeads(url, login);
  /** Runs a clone or a fetch of this clone with its progress bar. */
  let hearing: (() => void) | null = null;
  async function downloading<T>(kind: "clone" | "folders" | "complete", action: () => Promise<T>): Promise<T> {
    hearing ??= await repositoriesEvents.cloneProgress((p) => useWorkVM().now?.part(phaseOf(p.phase), p.percent));
    return useWorkVM().during(kind, action);
  }
  const cloneRepo = (url: string, parent: string, folder: string, login: string | null, options: CloneOptions) =>
    downloading("clone", () => repositoriesApi.cloneRepo(url, parent, folder, login, options));
  /** Top-level folders of a clone (the open one when no path is given), with their file counts. */
  const cloneFolders = (at = path()) => repositoriesApi.cloneFolders(at);
  /** Checks out these top-level folders only (null: every folder) in a clone, the open one by default. */
  const setCloneFolders = (folders: string[] | null, at = path()) =>
    downloading("folders", () => repositoriesApi.setCloneFolders(at, folders));
  /** Stops the clone, or This clone's fetch, that runs. */
  const cancelClone = () => void repositoriesApi.cancelClone();
  /** Asks for a folder to clone into; null when cancelled. */
  const pickCloneFolder = () => platformApi.pickFolder(t("dialogs.clone.pickerTitle"));

  // ── This clone ──

  const cloneState = computed(() => clone.state);
  const partial = computed(() => clone.partial);

  async function loadCloneState() {
    const at = repos.current?.path;
    if (!at) {
      clone.state = null;
      return;
    }
    try {
      const s = await repositoriesApi.cloneState(at);
      if (repos.current?.path === at) clone.state = s;
    } catch {
      if (repos.current?.path === at) clone.state = null;
    }
  }
  // Read again after every look at the repository; it is a few `git config` reads.
  watch(() => [repos.current?.path, repo.version], () => void loadCloneState(), { immediate: true });

  const cloneSize = () => repositoriesApi.cloneSize(path());

  /** Fetches more of the open clone: history, every file's contents, or every branch. */
  async function completeClone(action: CloneAction, more?: MoreHistory) {
    await downloading("complete", () => repositoriesApi.completeClone(path(), action, more));
  }

  /** After This clone changed: read it again. */
  const cloneChanged = () => loadCloneState();

  // ── Repository health ──

  const health = () => repositoriesApi.repoHealth(path());
  /** Runs `git maintenance` now. */
  const maintain = () => repositoriesApi.runMaintenance(path());
  const scheduleMaintenance = (on: boolean) => repositoriesApi.scheduleMaintenance(path(), on);

  // ── Publish ──

  const publishInfo = (host: string, login: string) => repositoriesApi.publishInfo(path(), host, login);

  /** Makes the repository on its host and pushes; `afterPublish` (closing the dialog) runs first. */
  async function publishRepo(publish: Publish, afterPublish: () => void) {
    const result = await useWorkVM().during("publish", () => repositoriesApi.publishRepo(path(), publish));
    afterPublish();
    notices.clearError();
    notices.say(result.message, { url: result.url });
    await useSyncVM().settled();
    await useForgeVM().load();
  }

  const picker = repoPicker(open, rememberWorktree, repositoriesApi.repoDetails);

  return {
    picker,
    list,
    current,
    defaultParent,
    isCurrent,
    suggestedParent,
    load,
    open,
    rememberWorktree,
    addFolders,
    addAndOpen,
    addExisting,
    folderOver,
    followDrops,
    remove,
    created,
    gitignoreTemplates,
    createRepo,
    remoteRepos,
    remoteHeads,
    cloneRepo,
    cloneFolders,
    setCloneFolders,
    cancelClone,
    pickCloneFolder,
    cloneState,
    partial,
    loadCloneState,
    cloneSize,
    completeClone,
    cloneChanged,
    health,
    maintain,
    scheduleMaintenance,
    publishInfo,
    publishRepo,
  };
});
