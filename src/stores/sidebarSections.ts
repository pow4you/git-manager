import { defineStore } from "pinia";
import { computed, ref } from "vue";
import { json, usePersisted } from "@/persisted";
import { useForgeStore } from "./forge";
import { useReposStore } from "./repos";

/** The sections of the sidebar, top to bottom. */
export const SECTION_IDS = ["local", "remote", "worktrees", "stashes", "pulls", "pipelines", "tags", "releases", "archive"] as const;
/** Sections that need the repository to be on GitHub or GitLab. */
const FORGE_SECTIONS: readonly SectionId[] = ["pulls", "pipelines", "releases"];
export type SectionId = (typeof SECTION_IDS)[number];

/** What the sidebar remembers per repository. */
interface SectionsState {
  /** Folded to their header line. */
  closed: SectionId[];
  /** Left out of the sidebar (its menu shows them again). */
  hidden: SectionId[];
  /** Heights set by dragging a section's lower edge, in pixels. */
  heights: Partial<Record<SectionId, number>>;
}

const DEFAULTS: SectionsState = { closed: ["tags", "releases", "archive"], hidden: [], heights: {} };

/** The sidebar's sections: which are open, hidden or given the whole height, their heights, and
 * the one filter over all of them. Kept per repository. */
export const useSidebarSectionsStore = defineStore("sidebarSections", () => {
  const repos = useReposStore();
  const forge = useForgeStore();

  const byRepo = usePersisted<Record<string, SectionsState>>("sidebar-sections", {}, json());
  const state = computed<SectionsState>(() => ({ ...DEFAULTS, ...byRepo.value[repos.current?.path ?? ""] }));
  function update(change: (s: SectionsState) => SectionsState) {
    const path = repos.current?.path;
    if (!path) return;
    byRepo.value = { ...byRepo.value, [path]: change(state.value) };
  }

  /** The text in the filter box; every section shows only what matches. */
  const filter = ref("");
  /** The section given the whole height (double-click on its header); not kept. */
  const maximized = ref<SectionId | null>(null);

  /** Sections that apply here: pull requests, pipelines and releases only with a forge. */
  const available = computed(() => SECTION_IDS.filter((id) => !FORGE_SECTIONS.includes(id) || !!forge.status?.repo));
  const visible = computed(() => available.value.filter((id) => !state.value.hidden.includes(id)));

  function isOpen(id: SectionId) {
    if (maximized.value) return maximized.value === id;
    return !state.value.closed.includes(id);
  }

  function toggle(id: SectionId) {
    if (maximized.value) {
      maximized.value = null;
      if (!isOpen(id)) setOpen(id, true);
      return;
    }
    setOpen(id, !isOpen(id));
  }

  function setOpen(id: SectionId, open: boolean) {
    update((s) => ({ ...s, closed: open ? s.closed.filter((x) => x !== id) : [...new Set([...s.closed, id])] }));
  }

  /** Gives the section the whole height, or gives the others theirs back. */
  function toggleMaximized(id: SectionId) {
    maximized.value = maximized.value === id ? null : id;
  }

  function isHidden(id: SectionId) {
    return state.value.hidden.includes(id);
  }

  function setHidden(id: SectionId, hidden: boolean) {
    if (hidden && maximized.value === id) maximized.value = null;
    update((s) => ({ ...s, hidden: hidden ? [...new Set([...s.hidden, id])] : s.hidden.filter((x) => x !== id) }));
  }

  function height(id: SectionId): number | null {
    return state.value.heights[id] ?? null;
  }

  function setHeight(id: SectionId, px: number) {
    update((s) => ({ ...s, heights: { ...s.heights, [id]: Math.round(px) } }));
  }

  /** One section back to its natural height. */
  function clearHeight(id: SectionId) {
    update((s) => {
      const heights = { ...s.heights };
      delete heights[id];
      return { ...s, heights };
    });
  }

  /** Every section back to its natural height. */
  function resetHeights() {
    update((s) => ({ ...s, heights: {} }));
  }

  const hasHeights = computed(() => Object.keys(state.value.heights).length > 0);

  return {
    filter,
    maximized,
    available,
    visible,
    hasHeights,
    isOpen,
    toggle,
    setOpen,
    toggleMaximized,
    isHidden,
    setHidden,
    height,
    setHeight,
    clearHeight,
    resetHeights,
  };
});
