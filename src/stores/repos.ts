import { defineStore } from "pinia";
import { computed, ref } from "vue";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import type { AddedRepo, RepoEntry } from "@/api";
import { api, errorText } from "@/api";
import { t } from "@/i18n";
import { text, usePersisted } from "@/persisted";
import { useGithubStore } from "./github";
import { useHistoryStore } from "./history";
import { useNoticesStore } from "./notices";
import { useRepoStore } from "./repo";
import { useSettingsStore } from "./settings";

/** The repositories the app knows and the one that is open. */
export const useReposStore = defineStore("repos", () => {
  const list = ref<RepoEntry[]>([]);
  const current = ref<RepoEntry | null>(null);
  /** Path of the repository open last, reopened on start. */
  const lastPath = usePersisted<string | null>("currentRepo", null, text);

  /** New repositories and clones go next to the current one by default, e.g. WebstormProjects. */
  const defaultParent = computed(() => current.value?.path.replace(/[\\/][^\\/]+[\\/]?$/, "") ?? "");

  /** Loads the list; returns the repository to open first. Throws. */
  async function load(): Promise<RepoEntry | null> {
    list.value = await api.listRepos();
    return list.value.find((r) => r.path === lastPath.value) ?? list.value[0] ?? null;
  }

  function setCurrent(repo: RepoEntry | null) {
    current.value = repo;
    lastPath.value = repo?.path ?? null;
  }

  /** Asks for a folder; null when cancelled. */
  async function pickFolder(): Promise<string | null> {
    const folder = await openDialog({ directory: true, title: t("repos.addDialogTitle") });
    return typeof folder === "string" ? folder : null;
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
        list.value = await api.addRepo(folder);
        // The folder may be inside the repo; the longest matching repo path is the one added.
        const picked = folder.replace(/\\/g, "/").toLowerCase();
        added =
          list.value
            .filter((r) => picked.startsWith(r.path.toLowerCase()))
            .sort((a, b) => b.path.length - a.path.length)[0] ?? added;
      } catch (e) {
        problems.push(errorText(e));
      }
    }
    return { added, problems };
  }

  /** Opens a repository (or none) and loads it. Other stores are reached here, not at setup,
   * because they read this one. */
  async function open(repo: RepoEntry | null) {
    const repoStore = useRepoStore();
    const github = useGithubStore();
    const history = useHistoryStore();
    setCurrent(repo);
    repoStore.reset();
    github.reset();
    history.reset();
    useNoticesStore().clear();
    await repoStore.refresh();
    history.scrollTop++;
    void github.load();
    void useSettingsStore().loadIdeName();
  }

  /** Adds folders and opens the last one that is a repository. */
  async function addAndOpen(folders: string[]) {
    const { added, problems } = await addFolders(folders);
    if (added) await open(added);
    const notices = useNoticesStore();
    if (problems.length) notices.fail(problems.join("\n"));
    else notices.clearError();
  }

  /** "Add existing...": pick a folder and open it. */
  async function addExisting() {
    const folder = await pickFolder();
    if (folder) await addAndOpen([folder]);
  }

  async function remove(repo: RepoEntry) {
    try {
      list.value = await api.removeRepo(repo.path);
      if (current.value?.path === repo.path) await open(list.value[0] ?? null);
    } catch (e) {
      useNoticesStore().fail(e);
    }
  }

  /** The new repository or clone dialog made one: open it. */
  async function created(added: AddedRepo, how: "created" | "cloned") {
    list.value = added.repos;
    await open(added.entry);
    const key = how === "created" ? "operations.repoCreated" : "operations.repoCloned";
    useNoticesStore().say(t(key, { name: added.entry.name, path: added.entry.path }));
  }

  return { list, current, defaultParent, load, setCurrent, pickFolder, addFolders, open, addAndOpen, addExisting, remove, created };
});
