import { defineStore } from "pinia";
import { computed, ref } from "vue";
import { usePersisted } from "@/persisted";
import { useRepoStore } from "./repo";

/** Graph search (Ctrl+F in History): the query and the commits that match. Plain state and
 * getters; the history view-model (`graphSearch`) asks git and steps through them. */
export const useGraphSearchStore = defineStore("graphSearch", () => {
  const repo = useRepoStore();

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

  return { open, query, diffs, focus, found, truncated, loading, current, matches, older, active, currentHash };
});
