import { computed, reactive, ref } from "vue";
import { json, usePersisted } from "@/persisted";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { dialogContext, dialogTask } from "../shared/dialogContext";
import { typedText } from "../shared/typedText";
import { useBranchesVM } from "@/viewmodels/branches";
import { useSyncVM } from "@/viewmodels/sync";
import { useRepositoriesVM } from "@/viewmodels/repositories";

/** Whether the last stash in each repository took untracked files, by repository path. */
const lastUntracked = usePersisted<Record<string, boolean>>("stash-untracked", {}, json());

/** Stash: the message, whether untracked files go too (as last time in this repository: `git
 * stash` leaves them behind by default), and saving it. */
function create(request: DialogRequest<"stash">) {
  const dialogs = useDialogsStore();
  const repositories = useRepositoriesVM();
  const { busy, error, run } = dialogTask();

  const kept = typedText<string>("stash", repositories.current?.path ?? "");
  const message = ref(kept.saved ?? "");
  kept.follow(() => (message.value.trim() ? message.value : null));
  function startOver() {
    kept.restored.value = false;
    message.value = "";
  }
  const untracked = ref(lastUntracked.value[repositories.current?.path ?? ""] ?? false);
  const branch = computed(() => useBranchesVM().branchInfo?.head ?? null);
  const hasUntracked = computed(() => useSyncVM().files.some((f) => f.untracked));
  const command = computed(
    () =>
      `git stash push${untracked.value ? " --include-untracked" : ""}${message.value.trim() ? ` -m "${message.value.trim()}"` : ""}`,
  );

  const close = () => dialogs.close(request);
  async function submit() {
    const current = repositories.current;
    if (busy.value || !current) return;
    await run(async () => {
      const s = await useSyncVM().saveStash(current.path, message.value, untracked.value);
      lastUntracked.value = { ...lastUntracked.value, [current.path]: untracked.value };
      kept.used();
      close();
      await useSyncVM().stashed(s);
    });
  }

  return reactive({ busy, error, message, restored: kept.restored, startOver, untracked, branch, hasUntracked, command, close, submit });
}

const context = dialogContext<ReturnType<typeof create>>("stash");
export const provideStash = (request: DialogRequest<"stash">) => context.provide(create(request));
export const useStash = context.use;
