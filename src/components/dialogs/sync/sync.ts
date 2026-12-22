import { computed, onBeforeUnmount, reactive, ref, watch } from "vue";
import type { Divergence, Receipt, StepConflict, Story } from "@/api";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { dialogContext } from "../shared/dialogContext";
import { errorText } from "@/format";
import { newest } from "@/newest";
import { useForgeVM } from "@/viewmodels/forge";
import { useSyncVM } from "@/viewmodels/sync";
import { useRepositoriesVM } from "@/viewmodels/repositories";

/**
 * Pull or Update from: how the branches differ, expected conflicts, what a rebase would rewrite,
 * and merge or rebase.
 */
function create(request: DialogRequest<"sync">) {
  const dialogs = useDialogsStore();
  const repositories = useRepositoriesVM();

  const mode = request.mode;
  /** A rebase was asked for: merging is not offered. */
  const rebaseOnly = request.how === "rebase";
  const bases = request.bases ?? [];
  const d = ref<Divergence>(request.info);
  const base = ref(request.info.other);
  const loading = ref(false);
  const error = ref<string | null>(null);

  // Another base for "Update from": compare again.
  watch(base, async (b) => {
    const path = repositories.current?.path;
    if (b === d.value.other || !path) return;
    loading.value = true;
    error.value = null;
    try {
      d.value = await useSyncVM().updateCheck(path, b);
    } catch (e) {
      error.value = errorText(e);
    } finally {
      loading.value = false;
    }
  });

  // The commits of both sides, what a rebase rewrites, then the commit it would stop on, which takes longer.
  const story = ref<Story | null>(null);
  const receipt = ref<Receipt | null>(null);
  const receiptError = ref<string | null>(null);
  const stop = ref<StepConflict | null>(null);
  const checking = ref(false);
  const receipts = newest();
  watch(
    d,
    async ({ other, ahead, behind }) => {
      const mine = receipts.begin();
      story.value = null;
      receipt.value = null;
      receiptError.value = null;
      stop.value = null;
      checking.value = false;
      const path = repositories.current?.path;
      if (!path || !ahead || !behind) return;
      try {
        const [sides, found] = await Promise.all([useSyncVM().divergenceStory(path, other), useSyncVM().rebaseReceipt(path, other)]);
        if (!mine()) return;
        story.value = sides;
        receipt.value = found;
        checking.value = true;
        const first = await useSyncVM().checkRebase(path, other);
        if (mine()) stop.value = first;
      } catch (e) {
        if (mine()) receiptError.value = errorText(e);
      } finally {
        if (mine()) checking.value = false;
      }
    },
    { immediate: true },
  );
  onBeforeUnmount(() => receipts.drop());

  const title = computed(() =>
    mode === "pull"
      ? t("dialogs.sync.titlePull", { other: d.value.other, branch: d.value.branch })
      : t("dialogs.sync.titleUpdate", { branch: d.value.branch }),
  );
  const summary = computed(() => {
    const x = d.value;
    if (x.behind === 0) return t("dialogs.sync.upToDate", { branch: x.branch, other: x.other });
    const theirs = t("dialogs.sync.theirs", { other: x.other, branch: x.branch }, x.behind);
    return x.ahead ? t("dialogs.sync.both", { theirs, branch: x.branch }, x.ahead) : t("dialogs.sync.theirsOnly", { theirs });
  });

  const close = () => dialogs.close(request);
  function choose(how: "merge" | "rebase") {
    close();
    useSyncVM().sync(mode, how, d.value.other);
  }

  /** Replacing the upstream is a way out only for a pull: another base is not this branch's copy. */
  const canForce = computed(() => mode === "pull" && !rebaseOnly && d.value.ahead > 0 && d.value.behind > 0);
  function forcePush() {
    close();
    useForgeVM().push(d.value.branch, true);
  }

  return reactive({ story, canForce, forcePush, mode, rebaseOnly, bases, d, base, loading, error, receipt, receiptError, stop, checking, title, summary, close, choose });
}

const context = dialogContext<ReturnType<typeof create>>("sync");
export const provideSync = (request: DialogRequest<"sync">) => context.provide(create(request));
export const useSync = context.use;
