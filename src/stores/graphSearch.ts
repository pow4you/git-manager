import { defineStore } from "pinia";
import { computed, ref, watch } from "vue";
import { api } from "@/api";
import { usePersisted } from "@/persisted";
import { useHistoryStore } from "./history";
import { useRepoStore } from "./repo";
import { useReposStore } from "./repos";
import { useUiStore } from "./ui";
import { newest } from "@/newest";

/** Git is asked this long after the last key. */
const DELAY_MS = 200;
/** At most this many matching commits. */
const LIMIT = 5000;

/** Graph search (Ctrl+F in History): matching commits marked in the graph, Enter and Shift+Enter
 * step through them, newest first. Matches older than the loaded history can load it. */
export const useGraphSearchStore = defineStore("graphSearch", () => {
  const repo = useRepoStore();
  const repos = useReposStore();
  const history = useHistoryStore();
  const ui = useUiStore();

  const open = ref(false);
  const query = ref("");
  /** Also search the changes (`git log -G`): slower, off by default. */
  const diffs = usePersisted("graph-search-diffs", false);
  /** Bumped to put the cursor in the field again (Ctrl+F while open). */
  const focus = ref(0);

  const found = ref<Set<string> | null>(null);
  const truncated = ref(false);
  const loading = ref(false);
  /** Which match is current, as an index into `matches`. */
  const current = ref(-1);

  const token = newest();
  let timer: ReturnType<typeof setTimeout> | undefined;
  /** After older history loaded: go on to the first match in it. */
  let stepAfterReload = false;

  /** Asks git for the matches. A new query goes to its first match; a reload (`keepPlace`) stays
   * on the current one. */
  function ask(keepPlace = false) {
    clearTimeout(timer);
    const mine = token.begin();
    const q = query.value.trim();
    const path = repos.current?.path;
    if (!open.value || !q || !path) {
      found.value = null;
      loading.value = false;
      current.value = -1;
      return;
    }
    loading.value = true;
    timer = setTimeout(async () => {
      try {
        const r = await api.graphSearch(path, q, diffs.value, LIMIT);
        if (!mine()) return;
        const was = currentHash.value;
        found.value = new Set(r.hashes);
        truncated.value = r.truncated;
        current.value = keepPlace && was ? matches.value.indexOf(was) : -1;
        if (current.value < 0 || stepAfterReload) step(1);
        stepAfterReload = false;
      } catch {
        if (mine()) found.value = new Set();
      } finally {
        if (mine()) loading.value = false;
      }
    }, DELAY_MS);
  }

  watch([query, diffs], () => ask());
  // Another repository closes the search; a reload asks again, as the loaded commits changed.
  watch(() => repos.current?.path, close);
  watch(
    () => repo.graph,
    () => open.value && query.value.trim() && ask(true),
  );

  /** The loaded commits that match, top to bottom. */
  const matches = computed(() => {
    const set = found.value;
    if (!set) return [];
    return (repo.graph?.rows ?? []).filter((r) => set.has(r.hash)).map((r) => r.hash);
  });
  /** Matches below the loaded history. */
  const older = computed(() => (found.value ? found.value.size - matches.value.length : 0));
  /** A search is showing: rows that do not match are dimmed. */
  const active = computed(() => open.value && found.value !== null);
  const currentHash = computed(() => matches.value[current.value] ?? null);

  function isMatch(hash: string): boolean {
    return !!found.value?.has(hash);
  }

  /** The next (1) or previous (-1) match, wrapping around; selects and shows it. */
  function step(delta: number) {
    const list = matches.value;
    if (!list.length) return;
    current.value = current.value < 0 && delta < 0 ? list.length - 1 : (current.value + delta + list.length) % list.length;
    history.selectAndReveal(list[current.value]);
  }

  /** Loads older history down to the newest match below the loaded rows. */
  function loadOlder() {
    stepAfterReload = true;
    const loaded = new Set((repo.graph?.rows ?? []).map((r) => r.hash));
    void repo.loadMoreHistory([...(found.value ?? [])].filter((h) => !loaded.has(h)));
  }

  function setQuery(q: string) {
    query.value = q;
  }

  function show() {
    ui.show("history");
    if (open.value) focus.value++;
    open.value = true;
  }

  function close() {
    open.value = false;
    query.value = "";
    clearTimeout(timer);
    token.drop();
    found.value = null;
    loading.value = false;
    current.value = -1;
  }

  return {
    open,
    query,
    diffs,
    focus,
    loading,
    truncated,
    matches,
    older,
    active,
    current,
    currentHash,
    isMatch,
    step,
    setQuery,
    show,
    close,
    loadOlder,
  };
});
