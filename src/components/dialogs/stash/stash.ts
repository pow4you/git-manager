import { computed, reactive, ref } from "vue";
import { json, usePersisted } from "@/persisted";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { dialogContext, dialogTask } from "../shared/dialogContext";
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

  const message = ref("");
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
      close();
      await useSyncVM().stashed(s);
    });
  }

  return reactive({ busy, error, message, untracked, branch, hasUntracked, command, close, submit });
}

const context = dialogContext<ReturnType<typeof create>>("stash");
export const provideStash = (request: DialogRequest<"stash">) => context.provide(create(request));
export const useStash = context.use;
