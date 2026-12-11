import { defineStore } from "pinia";
import { computed, ref } from "vue";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import type { RepoEntry } from "../api";
import { api, errorText } from "../api";
import { t } from "../i18n";
import { text, usePersisted } from "../persisted";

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

  async function remove(repo: RepoEntry) {
    list.value = await api.removeRepo(repo.path);
  }

  return { list, current, defaultParent, load, setCurrent, pickFolder, addFolders, remove };
});
