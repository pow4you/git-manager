import { computed, onMounted, reactive, ref } from "vue";
import type { CommitTargetCheck, OperationState } from "@/api";
import { shortSha } from "@/format";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { useNoticesStore } from "@/stores/notices";
import { dialogContext, dialogTask } from "../shared/dialogContext";
import { useAppVM } from "@/viewmodels/app";
import { useBranchesVM } from "@/viewmodels/branches";
import { useRewriteVM } from "@/viewmodels/rewrite";
import { useRepositoriesVM } from "@/viewmodels/repositories";

/** Move or copy one commit: the target branch, what that does, and doing it. */
function create(request: DialogRequest<"commitTarget">) {
  const dialogs = useDialogsStore();
  const repositories = useRepositoriesVM();
  const { busy, error, run } = dialogTask();

  const { mode, hash, subject } = request;
  const short = shortSha(hash);
  const current = computed(() => useBranchesVM().branchInfo?.head ?? null);
  // Moving takes the commit off the current branch, so the current branch is not a target.
  const targets = computed(() =>
    mode === "move" ? useBranchesVM().localBranches.filter((b) => b !== current.value) : useBranchesVM().localBranches,
  );
  const target = ref(targets.value.find((b) => b !== current.value) ?? targets.value[0] ?? "");

  /** A copy keeps the change ID; else it is a change of its own. */
  const sameChange = ref(false);

  // Conflict check before acting: every target is tried in memory once, when the dialog opens.
  // Submitting waits for it; if the check itself fails, the action stays possible, since the
  // backend refuses a move or copy that would conflict anyway.
  const check = ref<CommitTargetCheck | null>(null);
  const checking = ref(true);
  onMounted(async () => {
    const path = repositories.current?.path;
    if (path && targets.value.length)
      check.value = await useRewriteVM().checkCommitTargets(path, hash, targets.value, mode === "move").catch(() => null);
    checking.value = false;
  });
  /** Files that conflict when the commit lands on `b`; empty while unchecked or clean. */
  const conflictsOn = (b: string) => check.value?.targets.find((c) => c.target === b)?.files ?? [];
  const conflicts = computed(() => {
    const refusal = check.value?.refusal;
    if (refusal) return { files: [] as string[], refuses: true, message: refusal };
    const files = conflictsOn(target.value);
    if (files.length) {
      // Only a copy onto the checked-out branch runs in the work tree and can stop for them.
      const key = mode === "copy" && target.value === current.value ? "conflictsHere" : "conflictsElsewhere";
      return { files, refuses: key === "conflictsElsewhere", message: t(`dialogs.commitTarget.${key}`, { target: target.value, ide: useAppVM().ideName }, files.length) };
    }
    const replay = check.value?.replay;
    if (replay)
      return { files: replay.files, refuses: true, message: t("dialogs.commitTarget.replayConflicts", { subject: replay.subject, current: current.value ?? "" }, replay.files.length) };
    return null;
  });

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
    const path = repositories.current?.path;
    if (!target.value || busy.value || checking.value || !path || conflicts.value?.refuses) return;
    await run(async () => {
      let message: string;
      let state: OperationState | null = null;
      if (mode === "move") {
        message = await useRewriteVM().moveCommitNow(path, hash, target.value);
      } else {
        state = await useRewriteVM().copyCommitNow(path, hash, target.value, sameChange.value);
        message = state.conflicted.length ? "" : t("operations.copiedTo", { target: target.value });
      }
      close();
      useRewriteVM().afterOperation(state);
      useNoticesStore().say(message);
    });
  }

  return reactive({
    busy,
    error,
    mode,
    short,
    subject,
    current,
    targets,
    target,
    sameChange,
    checking,
    conflictsOn,
    conflicts,
    explanation,
    command,
    close,
    submit,
  });
}

const context = dialogContext<ReturnType<typeof create>>("commitTarget");
export const provideCommitTarget = (request: DialogRequest<"commitTarget">) => context.provide(create(request));
export const useCommitTarget = context.use;
