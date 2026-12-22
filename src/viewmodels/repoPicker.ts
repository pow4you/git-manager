// Part of the repositories view-model: the toolbar's repository picker: favourites first, then the
// last changed; while searching, the best matches. Built by `useRepositoriesVM` and read as
// `useRepositoriesVM().picker`; its state is the repoPicker store, the details are in the repos store.
import { computed, reactive } from "vue";
import type { RepoDetails, RepoEntry } from "@/gateway/repositories";
import { fuzzyFind } from "@/fuzzy";
import { newest } from "@/newest";
import { sortRepos } from "@/repoOrder";
import { useRepoPickerStore } from "@/stores/repoPicker";
import { useReposStore } from "@/stores/repos";
import { useSettingsStore } from "@/stores/settings";

/** One line of the picker. */
export interface RepoRow {
  repo: RepoEntry;
  /** Undefined until the repository was looked at once. */
  details: RepoDetails | undefined;
  favourite: boolean;
  /** Positions of the letters of the name that the search matched. */
  positions: readonly number[];
}

/** So many repositories are looked at at once. */
const AT_ONCE = 4;

/** Both are the repositories view-model's: picking a repository opens it; `look` asks for its details. */
export function repoPicker(open: (r: RepoEntry) => unknown, look: (path: string, pictures: boolean) => Promise<RepoDetails>) {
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
    const found = fuzzyFind(store.query, sorted, { text: (r) => r.name, boost: (r) => (isFavourite(r) ? 0.1 : 0) });
    return found.map((m) => ({
      repo: m.item,
      details: repos.details[m.item.path],
      favourite: isFavourite(m.item),
      positions: m.positions,
    }));
  });
  const active = computed(() => rows.value.find((r) => r.repo.path === store.activePath) ?? rows.value[0] ?? null);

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
    const list = rows.value;
    if (!list.length) return;
    const i = active.value ? list.indexOf(active.value) : -1;
    store.activePath = list[(i + delta + list.length) % list.length].repo.path;
  }

  /** Enter or a click: opens the repository. */
  function pick(r: RepoEntry) {
    close();
    void open(r);
  }

  return reactive({
    open: computed(() => store.open),
    query: computed(() => store.query),
    rows,
    active,
    toggleFavourite,
    show,
    close,
    setQuery,
    move,
    pick,
  });
}
