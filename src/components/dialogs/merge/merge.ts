import { computed, reactive, ref, watch } from "vue";
import type { MergePreview, OperationState } from "@/api";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { dialogContext } from "../shared/dialogContext";
import { typedText } from "../shared/typedText";
import { newest } from "@/newest";
import { useBranchesVM } from "@/viewmodels/branches";
import { errorText } from "@/format";
import { useRewriteVM } from "@/viewmodels/rewrite";
import { useRepositoriesVM } from "@/viewmodels/repositories";

/** Merge a branch into another: the target, what it brings, expected conflicts, the message. */
function create(request: DialogRequest<"merge">) {
  const dialogs = useDialogsStore();
  const repoPath = useRepositoriesVM().current?.path ?? "";
  const source = request.source;
  const targets = computed(() => useBranchesVM().localBranches.filter((b) => b !== source));
  const close = () => dialogs.close(request);

  const target = ref(request.target);
  const preview = ref<MergePreview | null>(null);
  const kept = typedText<string>("merge", repoPath, source, request.target);
  const message = ref(kept.saved ?? "");
  /** The message was edited: another target keeps it. */
  const touched = ref(kept.restored.value);
  kept.follow(() => (touched.value && message.value.trim() ? message.value : null));
  const loading = ref(false);
  const busy = ref(false);
  const error = ref<string | null>(null);

  function startOver() {
    kept.restored.value = false;
    touched.value = false;
    message.value = preview.value?.message ?? "";
  }

  const token = newest();
  watch(
    target,
    async (into) => {
      const mine = token.begin();
      loading.value = true;
      error.value = null;
      try {
        const p = await useRewriteVM().mergePreview(repoPath, source, into);
        if (!mine()) return;
        preview.value = p;
        if (!touched.value) message.value = p.message;
      } catch (e) {
        if (mine()) {
          preview.value = null;
          error.value = errorText(e);
        }
      } finally {
        if (mine()) loading.value = false;
      }
    },
    { immediate: true },
  );

  const command = computed(() => {
    // Left empty, the merge gets the suggested message.
    const msg = (message.value.trim() || (preview.value?.message ?? "")).split("\n")[0].replace(/"/g, '\\"');
    return preview.value?.targetCheckedOut
      ? `git merge --no-ff -m "${msg}" ${source}`
      : `git merge-tree ${target.value} ${source}, git commit-tree, git update-ref refs/heads/${target.value}`;
  });

  // Conflicts on a branch that is not checked out can only be resolved after switching to it.
  const needsSwitch = computed(() => !!preview.value && preview.value.conflicts.length > 0 && !preview.value.targetCheckedOut);

  function merged(state: OperationState) {
    close();
    void useRewriteVM().merged(state, source, target.value);
  }

  async function merge(switchFirst = false) {
    busy.value = true;
    error.value = null;
    try {
      if (switchFirst) await useBranchesVM().switchBranch(repoPath, target.value);
      const state = await useRewriteVM().mergeBranch(repoPath, source, target.value, message.value);
      kept.used();
      merged(state);
    } catch (e) {
      error.value = errorText(e);
      if (switchFirst) merged(await useRewriteVM().operationState(repoPath));
    } finally {
      busy.value = false;
    }
  }

  return reactive({ source, targets, target, preview, message, touched, restored: kept.restored, startOver, loading, busy, error, command, needsSwitch, close, merge });
}

const context = dialogContext<ReturnType<typeof create>>("merge");
export const provideMerge = (request: DialogRequest<"merge">) => context.provide(create(request));
export const useMerge = context.use;
