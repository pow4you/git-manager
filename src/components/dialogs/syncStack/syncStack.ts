import { computed, onMounted, reactive, ref } from "vue";
import type { BranchPlan, SyncStackPreview } from "@/gateway/stacks";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { useStacksVM } from "@/viewmodels/stacks";
import { dialogTask } from "../shared/dialogContext";

/** Sync a stack: what would happen to each branch, which landed ones to archive, and whether the
 * rebased ones are pushed. A failed sync looks again, since the stack may have changed. */
export function useSyncStack(request: DialogRequest<"syncStack">) {
  const stacks = useStacksVM();
  const preview = ref<SyncStackPreview | null>(null);
  const loading = ref(true);
  const syncing = ref(false);
  /** The landed branches to archive. */
  const archived = ref<string[]>([]);
  const push = ref(true);
  const { busy, error, run } = dialogTask();

  async function look() {
    loading.value = true;
    await run(async () => {
      const p = await stacks.previewSync(request.branch);
      preview.value = p;
      archived.value = p.branches.filter((b) => b.plan === "landed" && !b.checkedOut).map((b) => b.branch);
    });
    loading.value = false;
  }
  onMounted(look);

  const branches = computed(() => preview.value?.branches ?? []);
  const pushes = computed(() => branches.value.filter((b) => b.push));
  const requests = computed(() => branches.value.filter((b) => b.requestBase));
  const canPush = computed(() => pushes.value.length > 0 || requests.value.length > 0);
  const something = computed(
    () =>
      !!preview.value?.pulled ||
      archived.value.length > 0 ||
      branches.value.some((b) => b.plan === "rebased") ||
      (push.value && canPush.value),
  );
  const canSync = computed(() => !busy.value && !loading.value && something.value);

  const command = computed(() => {
    const remote = pushes.value[0]?.push?.split("/")[0] ?? "";
    return `git push --atomic --force-with-lease ${remote} ${pushes.value.map((b) => b.branch).join(" ")}`;
  });

  /** What happens to a branch, in a few words. */
  function says(b: BranchPlan): string {
    const because = b.because[0] ?? "";
    return t(`dialogs.syncStack.${b.plan}`, { onto: b.onto, subject: b.subject, below: b.below ?? "", because }, b.receipt?.commits.length ?? 0);
  }
  function archive(branch: string, yes: boolean) {
    archived.value = yes ? [...archived.value, branch] : archived.value.filter((b) => b !== branch);
  }

  const close = () => useDialogsStore().close(request);
  async function sync() {
    const p = preview.value;
    if (!p || !canSync.value) return;
    syncing.value = true;
    await run(() => stacks.sync(request.branch, p.basis, archived.value, push.value && canPush.value, close));
    syncing.value = false;
  }

  return reactive({ preview, loading, syncing, busy, error, archived, push, branches, pushes, requests, canPush, something, canSync, command, says, archive, look, sync, close });
}
