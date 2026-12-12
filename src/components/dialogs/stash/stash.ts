import { computed, reactive, ref } from "vue";
import { api } from "@/api";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { useOperationsStore } from "@/stores/operations";
import { useRepoStore } from "@/stores/repo";
import { useReposStore } from "@/stores/repos";
import { dialogContext, dialogTask } from "../shared/dialogContext";

/** Stash: the message, whether untracked files go too, and saving it. */
function create(request: DialogRequest<"stash">) {
  const dialogs = useDialogsStore();
  const repo = useRepoStore();
  const repos = useReposStore();
  const { busy, error, run } = dialogTask();

  const message = ref("");
  const untracked = ref(false);
  const branch = computed(() => repo.branchInfo?.head ?? null);
  const hasUntracked = computed(() => repo.files.some((f) => f.untracked));
  const command = computed(
    () =>
      `git stash push${untracked.value ? " --include-untracked" : ""}${message.value.trim() ? ` -m "${message.value.trim()}"` : ""}`,
  );

  const close = () => dialogs.close(request);
  async function submit() {
    const current = repos.current;
    if (busy.value || !current) return;
    await run(async () => {
      const s = await api.stashSave(current.path, message.value, untracked.value);
      close();
      await useOperationsStore().stashed(s);
    });
  }

  return reactive({ busy, error, message, untracked, branch, hasUntracked, command, close, submit });
}

const context = dialogContext<ReturnType<typeof create>>("stash");
export const provideStash = (request: DialogRequest<"stash">) => context.provide(create(request));
export const useStash = context.use;
