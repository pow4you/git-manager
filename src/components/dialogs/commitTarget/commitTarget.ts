import { computed, reactive, ref } from "vue";
import type { OperationState } from "@/api";
import { api } from "@/api";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { useNoticesStore } from "@/stores/notices";
import { useOperationsStore } from "@/stores/operations";
import { useRepoStore } from "@/stores/repo";
import { useReposStore } from "@/stores/repos";
import { dialogContext, dialogTask } from "../shared/dialogContext";

/** Move or copy one commit: the target branch, what that does, and doing it. */
function create(request: DialogRequest<"commitTarget">) {
  const dialogs = useDialogsStore();
  const repo = useRepoStore();
  const repos = useReposStore();
  const { busy, error, run } = dialogTask();

  const { mode, hash, subject } = request;
  const short = hash.slice(0, 7);
  const current = computed(() => repo.branchInfo?.head ?? null);
  // Moving takes the commit off the current branch, so the current branch is not a target.
  const targets = computed(() =>
    mode === "move" ? repo.localBranches.filter((b) => b !== current.value) : repo.localBranches,
  );
  const target = ref(targets.value.find((b) => b !== current.value) ?? targets.value[0] ?? "");

  const explanation = computed(() => {
    if (mode === "move")
      return t("dialogs.commitTarget.moveExplained", { subject, target: target.value, current: current.value ?? "" });
    if (target.value === current.value) return t("dialogs.commitTarget.cherryPickExplained", { target: target.value });
    return t("dialogs.commitTarget.copyExplained", { subject, target: target.value });
  });
  const command = computed(() =>
    mode === "move"
      ? `git merge-tree + git commit-tree onto ${target.value}; git reset --keep (on ${current.value})`
      : target.value === current.value
        ? `git cherry-pick ${short}`
        : `git merge-tree + git commit-tree onto ${target.value}; git update-ref`,
  );

  const close = () => dialogs.close(request);
  async function submit() {
    const path = repos.current?.path;
    if (!target.value || busy.value || !path) return;
    await run(async () => {
      let message: string;
      let state: OperationState | null = null;
      if (mode === "move") {
        message = await api.moveCommit(path, hash, target.value);
      } else {
        state = await api.copyCommit(path, hash, target.value);
        message = state.conflicted.length ? "" : t("operations.copiedTo", { target: target.value });
      }
      close();
      useOperationsStore().afterOperation(state);
      useNoticesStore().say(message);
      await repo.refresh();
    });
  }

  return reactive({ busy, error, mode, short, subject, current, targets, target, explanation, command, close, submit });
}

const context = dialogContext<ReturnType<typeof create>>("commitTarget");
export const provideCommitTarget = (request: DialogRequest<"commitTarget">) => context.provide(create(request));
export const useCommitTarget = context.use;
