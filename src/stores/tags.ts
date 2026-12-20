import { defineStore } from "pinia";
import { computed, ref } from "vue";
import type { Tag } from "@/gateway/branches";
import type { RemoteTags } from "@/gateway/tags";
import { compareVersions } from "@/tagVersions";
import { useForgeStore } from "./forge";
import { useRepoStore } from "./repo";

/** Where a tag is: here and on the remote, only here, only on the remote, or different there. */
export type TagPlace = "both" | "local" | "remote" | "differs" | "unknown";

/** A tag as the Tags section lists it: a local tag, or one only a remote has. */
export interface TagRow {
  name: string;
  /** The commit, for local tags; null for a tag only the remote has. */
  hash: string | null;
  date: number;
  annotated: boolean;
  place: TagPlace;
  local: Tag | null;
}

/**
 * The tags of the open repository with what the remotes had when last asked. Plain state and
 * what follows from it; the tags view-model (`@/viewmodels/tags`) fills it.
 */
export const useTagsStore = defineStore("tags", () => {
  const repo = useRepoStore();
  const forge = useForgeStore();

  /** What the remotes had when last asked; null before the first answer or without a repository. */
  const remote = ref<RemoteTags | null>(null);
  /** The remotes are being asked right now. */
  const checking = ref(false);

  /** The remote tags are compared with: the one GitHub uses, else origin, else the first. */
  const mainRemote = computed(() => {
    const names = Object.keys(remote.value?.remotes ?? {});
    const gh = forge.status?.repo?.remote;
    if (gh && names.includes(gh)) return gh;
    return names.includes("origin") ? "origin" : (names[0] ?? null);
  });
  /** Every remote the repository has, for Push and Delete: those asked for tags, and those with branches. */
  const remotes = computed(() => [
    ...new Set([
      ...Object.keys(remote.value?.remotes ?? {}),
      ...Object.keys(remote.value?.errors ?? {}),
      ...(repo.branchInfo?.branches ?? []).filter((b) => b.kind === "remote" && b.remote).map((b) => b.remote!),
    ]),
  ]);
  /** Remotes that could not be asked last time, with git's message. */
  const errors = computed(() => Object.entries(remote.value?.errors ?? {}));

  /** Local tags by version, newest first, then tags only the main remote has. */
  const rows = computed<TagRow[]>(() => {
    const local = repo.branchInfo?.tags ?? [];
    const theirs = mainRemote.value ? remote.value?.remotes[mainRemote.value] : undefined;
    const objects = remote.value?.local ?? {};
    const out: TagRow[] = local.map((tag) => {
      let place: TagPlace = "unknown";
      if (theirs) {
        const there = theirs[tag.name];
        place = !there ? "local" : objects[tag.name] && there !== objects[tag.name] ? "differs" : "both";
      }
      return { name: tag.name, hash: tag.hash, date: tag.date, annotated: tag.annotated, place, local: tag };
    });
    const mine = new Set(local.map((x) => x.name));
    for (const name of Object.keys(theirs ?? {}))
      if (!mine.has(name)) out.push({ name, hash: null, date: 0, annotated: false, place: "remote", local: null });
    return out.sort((a, b) => compareVersions(a.name, b.name));
  });

  return { remote, checking, errors, mainRemote, remotes, rows };
});
