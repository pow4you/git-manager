import { defineStore } from "pinia";
import { ref } from "vue";
import type { Release } from "@/api";

/** The key a release is known by in the sidebar (GitLab releases have no id). */
export const releaseKey = (r: Release) => `${r.id}-${r.tag}`;

/** The files of releases: which releases are folded open in the sidebar. */
export const useReleaseFilesStore = defineStore("releaseFiles", () => {
  /** Releases folded open, for this session; all start folded. */
  const open = ref(new Set<string>());

  const isOpen = (r: Release) => open.value.has(releaseKey(r));

  function toggle(r: Release) {
    const next = new Set(open.value);
    if (!next.delete(releaseKey(r))) next.add(releaseKey(r));
    open.value = next;
  }

  return { open, isOpen, toggle };
});
