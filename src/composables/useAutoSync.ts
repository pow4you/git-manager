import { onBeforeUnmount } from "vue";
import { useSyncVM } from "@/viewmodels/sync";

/**
 * Keeps the open repository current without a click, while the component that calls it (the app's
 * window) is mounted: the file watcher, focus and the remote checks. The work is the sync
 * view-model's (`startAutoSync`).
 */
export function useAutoSync() {
  const sync = useSyncVM();
  sync.startAutoSync();
  onBeforeUnmount(() => sync.stopAutoSync());
}
