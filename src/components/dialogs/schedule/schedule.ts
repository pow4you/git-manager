import { computed, onMounted, reactive, ref } from "vue";
import type { DripSource, QueueState } from "@/api";
import { api, errorText } from "@/api";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { useChangesStore } from "@/stores/changes";
import { useNoticesStore } from "@/stores/notices";
import { useQueueStore } from "@/stores/queue";
import { useReposStore } from "@/stores/repos";
import { formatWhen, fromLocalInput, nextHour, nowSecs, toLocalInput } from "@/when";
import { dialogContext } from "../shared/dialogContext";

const TITLES = { push: "dialogs.schedule.titlePush", drip: "dialogs.schedule.titleDrip", commit: "dialogs.schedule.titleCommit" } as const;

const isWeekend = (d: Date) => d.getDay() === 0 || d.getDay() === 6;

/**
 * Schedule. push: the whole branch at one time. drip: its unpushed commits one at a time, spaced
 * by an interval or daily. commit: what is staged now, committed later with `message`.
 */
function create(request: DialogRequest<"schedule">) {
  const dialogs = useDialogsStore();
  const repoPath = useReposStore().current?.path ?? "";
  const { mode, branch, message } = request;
  const close = () => dialogs.close(request);
  const title = t(TITLES[mode], { branch });

  const busy = ref(false);
  const error = ref<string | null>(null);

  const start = ref(toLocalInput(nextHour()));
  const startSecs = computed(() => fromLocalInput(start.value));
  const tooEarly = computed(() => startSecs.value !== null && startSecs.value < nowSecs() - 60);

  // Drip-feed spacing.
  const source = ref<DripSource | null>(null);
  const loading = ref(mode === "drip");
  const spacing = ref<"interval" | "daily">("interval");
  const every = ref(2);
  const unit = ref<"minutes" | "hours">("hours");
  const dailyAt = ref("10:00");
  const skipWeekends = ref(true);

  onMounted(async () => {
    if (mode !== "drip") return;
    try {
      source.value = await api.dripSource(repoPath, branch);
      if (!source.value.commits.length) error.value = t("dialogs.schedule.allPushed", { remote: source.value.remote, branch });
    } catch (e) {
      error.value = errorText(e);
    } finally {
      loading.value = false;
    }
  });

  /** One push time per commit, in order. */
  const dues = computed<number[]>(() => {
    const n = source.value?.commits.length ?? 0;
    const s = startSecs.value;
    if (!n || s === null) return [];
    if (spacing.value === "interval") {
      const step = Math.max(1, every.value || 1) * (unit.value === "hours" ? 3600 : 60);
      return Array.from({ length: n }, (_, i) => s + i * step);
    }
    const [h, m] = dailyAt.value.split(":").map(Number);
    const d = new Date(s * 1000);
    d.setHours(h || 0, m || 0, 0, 0);
    if (d.getTime() / 1000 < s) d.setDate(d.getDate() + 1);
    const out: number[] = [];
    while (out.length < n) {
      if (!(skipWeekends.value && isWeekend(d))) out.push(Math.floor(d.getTime() / 1000));
      d.setDate(d.getDate() + 1);
    }
    return out;
  });

  const canQueue = computed(
    () =>
      !busy.value &&
      startSecs.value !== null &&
      !tooEarly.value &&
      (mode !== "drip" || dues.value.length > 0) &&
      (mode !== "commit" || !!message?.trim()),
  );

  async function queue() {
    if (!canQueue.value || startSecs.value === null) return;
    busy.value = true;
    error.value = null;
    try {
      let state: QueueState;
      let text: string;
      if (mode === "push") {
        state = await api.queuePush(repoPath, branch, startSecs.value);
        text = t("dialogs.schedule.queuedPush", { branch, when: formatWhen(startSecs.value) });
      } else if (mode === "drip") {
        state = await api.queueDrip(repoPath, branch, dues.value);
        text = t("dialogs.schedule.queuedDrip", { branch, when: formatWhen(dues.value[0]) }, dues.value.length);
      } else {
        state = await api.queueCommit(repoPath, message ?? "", startSecs.value);
        text = t("dialogs.schedule.queuedCommit", { branch, when: formatWhen(startSecs.value) });
        // The message went with it.
        useChangesStore().clearMessage();
      }
      close();
      useQueueStore().state = state;
      useNoticesStore().say(text);
    } catch (e) {
      error.value = errorText(e);
    } finally {
      busy.value = false;
    }
  }

  return reactive({
    mode,
    branch,
    message,
    title,
    busy,
    error,
    start,
    tooEarly,
    source,
    loading,
    spacing,
    every,
    unit,
    dailyAt,
    skipWeekends,
    dues,
    canQueue,
    close,
    queue,
  });
}

const context = dialogContext<ReturnType<typeof create>>("schedule");
export const provideSchedule = (request: DialogRequest<"schedule">) => context.provide(create(request));
export const useSchedule = context.use;
