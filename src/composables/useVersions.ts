import { onBeforeUnmount, ref, shallowRef, watch } from "vue";
import type { FileSide } from "@/api";
import type { DiffSource } from "@/composables/useDiff";
import { mimeType } from "@/media/kinds";
import { newest } from "@/newest";
import { useNoticesStore } from "@/stores/notices";
import { useReposStore } from "@/stores/repos";
import { useChangesVM } from "@/viewmodels/changes";
import { useSyncVM } from "@/viewmodels/sync";

/** Files larger than this are only read when asked, in bytes. */
const LARGE = 50_000_000;

export interface Version {
  data: Uint8Array;
  url: string;
}
export interface Versions {
  old: Version | null;
  new: Version | null;
}

const same = (a: Uint8Array | undefined, b: Uint8Array | null) => (a && b ? a.length === b.length && a.every((v, i) => v === b[i]) : !a && !b);

/** A file's contents before and after the change a diff shows. Read again when the work tree
 * changes, and replaced only when they are different, so a playing video goes on. */
export function useVersions(source: () => DiffSource) {
  const repos = useReposStore();
  const changes = useChangesVM();
  const versions = shallowRef<Versions | null>(null);
  /** Why there is nothing to show: a size to ask about first, or one that is too large. */
  const stopped = ref<{ why: "ask" | "large" | "lfs"; size: number } | null>(null);
  let agreed = "";

  const drop = (v: Versions | null) => [v?.old, v?.new].forEach((x) => x && URL.revokeObjectURL(x.url));
  const loads = newest();

  async function load() {
    const current = loads.begin();
    const repo = repos.current?.path;
    const { file, commit } = source();
    const path = file?.path ?? commit?.path;
    if (!repo || !path) return;
    try {
      const sides = await changes.fileSides(repo, commit?.hash ?? null, path, file?.oldPath ?? commit?.oldPath ?? null);
      if (!current()) return;
      const both = [sides.old, sides.new].filter((s): s is FileSide => !!s);
      const size = Math.max(0, ...both.map((s) => s.size));
      const why = both.some((s) => s.tooLarge) ? "large" : both.some((s) => s.lfsMissing) ? "lfs" : size > LARGE && agreed !== path ? "ask" : null;
      stopped.value = why && { why, size };
      if (why) return;
      const read = (s: FileSide | null) => (s ? changes.fileBytes(repo, path, s.blob) : null);
      const [a, b] = await Promise.all([read(sides.old), read(sides.new)]);
      if (!current()) return;
      const before = versions.value;
      if (before && same(before.old?.data, a) && same(before.new?.data, b)) return;
      const version = (data: Uint8Array | null): Version | null => data && { data, url: URL.createObjectURL(new Blob([data as BlobPart], { type: mimeType(path) })) };
      versions.value = { old: version(a), new: version(b) };
      drop(before);
    } catch (e) {
      if (current()) useNoticesStore().fail(e);
    }
  }
  /** Reads a large file after all. */
  function readLarge() {
    agreed = source().file?.path ?? source().commit?.path ?? "";
    void load();
  }

  watch(() => (source().file ? useSyncVM().version : 0), load, { immediate: true });
  onBeforeUnmount(() => {
    loads.drop();
    drop(versions.value);
  });

  return { versions, stopped, readLarge };
}
