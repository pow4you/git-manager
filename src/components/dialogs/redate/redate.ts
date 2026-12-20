import { computed, onMounted, reactive, ref } from "vue";
import type { RedateSource } from "@/api";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { useNoticesStore } from "@/stores/notices";
import { defaultWindow, segments, spread } from "@/spread";
import { offsetAt, toDateInput } from "@/when";
import { dialogContext, dialogTask } from "../shared/dialogContext";
import { errorText } from "@/format";
import { useSyncVM } from "@/viewmodels/sync";
import { useRewriteVM } from "@/viewmodels/rewrite";
import { useRepositoriesVM } from "@/viewmodels/repositories";

/**
 * Spread commit dates: the unpushed commits of a branch, the oldest one that gets a new date, the
 * window the dates fall in, and the dates that gives.
 */
function create(request: DialogRequest<"redate">) {
  const dialogs = useDialogsStore();
  const repoPath = useRepositoriesVM().current?.path ?? "";
  const branch = request.branch;
  const close = () => dialogs.close(request);

  const source = ref<RedateSource | null>(null);
  const loading = ref(true);
  const { busy, error, run } = dialogTask();

  /** Index of the oldest commit that gets a new date; every later one does too. */
  const startIndex = ref(0);
  const win = ref(defaultWindow());

  onMounted(async () => {
    try {
      const s = await useRewriteVM().loadRedate(repoPath, branch);
      source.value = s;
      const first = s.baseTime ?? s.commits[0]?.authorTime;
      if (first) win.value.fromDate = toDateInput(first);
      if (!s.commits.length) error.value = t("dialogs.redate.allPushed", { branch });
    } catch (e) {
      error.value = errorText(e);
    } finally {
      loading.value = false;
    }
  });

  const range = computed(() => source.value?.commits.slice(startIndex.value) ?? []);
  const hasMerge = computed(() => range.value.some((c) => c.merge));

  /** The earliest allowed new date: after the commit the range builds on. */
  const minTime = computed(() => {
    const s = source.value;
    if (!s) return 0;
    const prev = startIndex.value === 0 ? s.baseTime : s.commits[startIndex.value - 1].commitTime;
    return (prev ?? 0) + 60;
  });

  const plan = computed(() =>
    spread(
      range.value.map((c) => c.hash),
      segments(win.value, minTime.value),
    ),
  );
  const planError = computed(() => (typeof plan.value === "string" ? plan.value : null));
  /** The new dates, from the start commit on. */
  const times = computed(() => (typeof plan.value === "string" ? [] : plan.value));

  const canApply = computed(
    () => !busy.value && !loading.value && range.value.length > 0 && !hasMerge.value && times.value.length === range.value.length,
  );

  async function apply() {
    if (!canApply.value) return;
    await run(async () => {
      const msg = await useRewriteVM().applyRedate(
        repoPath,
        branch,
        range.value.map((c, i) => ({ hash: c.hash, time: times.value[i], offset: offsetAt(times.value[i]) })),
      );
      close();
      useNoticesStore().say(msg);
      await useSyncVM().refresh();
    });
  }

  return reactive({ branch, source, loading, busy, error, startIndex, win, range, hasMerge, planError, times, canApply, close, apply });
}

const context = dialogContext<ReturnType<typeof create>>("redate");
export const provideRedate = (request: DialogRequest<"redate">) => context.provide(create(request));
export const useRedate = context.use;
