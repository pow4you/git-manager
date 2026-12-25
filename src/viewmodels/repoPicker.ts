// Part of the repositories view-model: the toolbar's repository picker: favourites first, then the
// last changed, each with its worktrees under it; while searching, the best matches. Built by `useRepositoriesVM` and read as
// `useRepositoriesVM().picker`; its state is the repoPicker store, the details are in the repos store.
import { computed, reactive } from "vue";
import type { LinkedWorktree, RepoDetails, RepoEntry } from "@/gateway/repositories";
import { newest } from "@/newest";
import type { FoundRepo } from "@/repoFind";
import { findRepos } from "@/repoFind";
import { sortRepos } from "@/repoOrder";
import { useRepoPickerStore } from "@/stores/repoPicker";
import { useReposStore } from "@/stores/repos";
import { useSettingsStore } from "@/stores/settings";

/** One repository of the picker. */
export interface RepoRow extends FoundRepo {
  /** Undefined until the repository was looked at once. */
  details: RepoDetails | undefined;
  favourite: boolean;
}

/** So many repositories are looked at at once. */
const AT_ONCE = 4;

/** All are the repositories view-model's: picking a repository opens it, a worktree is remembered as
 * one first; `look` asks for a repository's details. */
export function repoPicker(
  open: (r: RepoEntry) => unknown,
  rememberWorktree: (r: RepoEntry) => void,
  look: (path: string, pictures: boolean) => Promise<RepoDetails>,
) {
  const store = useRepoPickerStore();
  const repos = useReposStore();
  const settings = useSettingsStore();
  const looks = newest();

  const isFavourite = (r: RepoEntry) => repos.favourites.includes(r.path);

  function toggleFavourite(r: RepoEntry) {
    repos.favourites = isFavourite(r) ? repos.favourites.filter((p) => p !== r.path) : [...repos.favourites, r.path];
  }

  const rows = computed<RepoRow[]>(() => {
    const sorted = sortRepos(repos.list, isFavourite, (r) => repos.details[r.path]?.edited);
    const found = findRepos(store.query, sorted, repos.details, (r) => (isFavourite(r) ? 0.1 : 0));
    return found.map((f) => ({ ...f, details: repos.details[f.repo.path], favourite: isFavourite(f.repo) }));
  });
  /** What Up, Down and Enter go over, as shown: each repository, then its worktrees. */
  const lines = computed(() =>
    rows.value.flatMap((r) => [
      { path: r.repo.path, pick: () => pick(r.repo) },
      ...r.worktrees.map((w) => ({ path: w.worktree.path, pick: () => pickWorktree(w.worktree) })),
    ]),
  );
  /** Until a key moved: the first line, or its worktree when the search matched only that. */
  const first = computed(() => {
    const row = rows.value[0];
    return store.query.trim() && row && !row.positions.length && row.worktrees.length ? 1 : 0;
  });
  const active = computed(() => lines.value.find((l) => l.path === store.activePath) ?? lines.value[first.value] ?? null);
  /** The path of the highlighted repository or worktree. */
  const activePath = computed(() => active.value?.path ?? null);

  /**
   * Looks at every repository again. What was known stays on screen meanwhile, and all of it is
   * replaced together, so the rows move at most once.
   */
  async function loadDetails() {
    const current = looks.begin();
    const waiting = [...repos.list];
    const found: Record<string, RepoDetails> = {};
    const work = async () => {
      for (let r = waiting.shift(); r && current(); r = waiting.shift()) {
        try {
          found[r.path] = await look(r.path, settings.values.authorPictures);
        } catch {
          // What was known about it stays.
          if (repos.details[r.path]) found[r.path] = repos.details[r.path];
        }
      }
    };
    await Promise.all(Array.from({ length: AT_ONCE }, work));
    if (current()) repos.details = found;
  }

  function show() {
    store.query = "";
    store.activePath = null;
    store.open = true;
    void loadDetails();
  }

  function close() {
    store.open = false;
  }

  function setQuery(q: string) {
    store.query = q;
    store.activePath = null;
  }

  function move(delta: number) {
    const list = lines.value;
    if (!list.length) return;
    const i = active.value ? list.indexOf(active.value) : -1;
    store.activePath = list[(i + delta + list.length) % list.length].path;
  }

  /** Enter or a click: opens the repository. */
  function pick(r: RepoEntry) {
    close();
    void open(r);
  }

  /** Opens a worktree of a repository in this window; a restart reopens it too. */
  function pickWorktree(w: LinkedWorktree) {
    const entry = { path: w.path, name: w.name };
    rememberWorktree(entry);
    pick(entry);
  }

  return reactive({
    open: computed(() => store.open),
    query: computed(() => store.query),
    rows,
    activePath,
    isFavourite,
    toggleFavourite,
    show,
    close,
    setQuery,
    move,
    pick,
    pickWorktree,
    pickActive: () => active.value?.pick(),
  });
}
