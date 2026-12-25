import { computed, onMounted, reactive, ref } from "vue";
import type { DripSource } from "@/gateway/queue";
import { errorText, formatWhen } from "@/format";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { useNoticesStore } from "@/stores/notices";
import { useQueueVM } from "@/viewmodels/queue";
import { fromLocalInput, nextHour, nowSecs, toLocalInput } from "@/when";
import { dialogContext, dialogTask } from "../shared/dialogContext";
import { useOutgoing } from "../shared/outgoing";
import { useChangesVM } from "@/viewmodels/changes";
import { formCheck } from "../shared/formCheck";

const TITLES = { push: "dialogs.schedule.titlePush", drip: "dialogs.schedule.titleDrip", commit: "dialogs.schedule.titleCommit" } as const;

const isWeekend = (d: Date) => d.getDay() === 0 || d.getDay() === 6;

/**
 * Schedule. push: the whole branch at one time. drip: its unpushed commits one at a time, spaced
 * by an interval or daily. commit: the commits of a reviewed plan, put on their branches later.
 */
function create(request: DialogRequest<"schedule">) {
  const dialogs = useDialogsStore();
  const queueVM = useQueueVM();
  const { mode, branch } = request;
  /** The commits to queue, each with the branch it goes on. */
  const plan = request.mode === "commit" ? request.plan : null;
  const commits = (plan?.commits ?? []).map((c) => ({ message: c.message, branch: plan?.lanes[c.lane]?.branch || branch }));
  const onBranches = [...new Set(commits.map((c) => c.branch))];
  /** Branches whose changes leave the work tree, so their files must not be edited until then. */
  const leaving = plan ? plan.lanes.filter((l, i) => i > 0 && !(plan.mergeBack && l.kind === "new")).map((l) => l.branch) : [];
  const close = () => dialogs.close(request);
  const title =
    onBranches.length > 1 ? t("dialogs.schedule.titleCommits", { n: onBranches.length }) : t(TITLES[mode], { branch: onBranches[0] ?? branch });

  const { busy, error, run } = dialogTask();

  // What is worth a look about the commits, now rather than when nobody is there.
  const outgoing = useOutgoing(branch);
  if (mode !== "commit") onMounted(outgoing.load);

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
  /** Commits that failed their check stop the drip-feed, unless this is ticked. */
  const failing = computed(() => source.value?.failing ?? []);
  const failed = (hash: string) => failing.value.some((c) => c.hash === hash);
  const allowFailing = ref(false);

  onMounted(async () => {
    if (mode !== "drip") return;
    try {
      source.value = await queueVM.dripSource(branch);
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
      (mode !== "drip" || (dues.value.length > 0 && (!failing.value.length || allowFailing.value))) &&
      (mode !== "commit" || commits.length > 0),
  );

  const form = formCheck((asked) => ({
    start: (tooEarly.value && t("dialogs.schedule.tooEarly")) || (asked && startSecs.value === null && t("common.needed")),
  }));

  async function queue() {
    const at = startSecs.value;
    if (!canQueue.value || !form.passes() || at === null) return;
    await run(async () => {
      let text: string;
      if (mode === "push") {
        await queueVM.schedulePush(branch, at);
        text = t("dialogs.schedule.queuedPush", { branch, when: formatWhen(at) });
      } else if (mode === "drip") {
        await queueVM.scheduleDrip(branch, dues.value, allowFailing.value);
        text = t("dialogs.schedule.queuedDrip", { branch, when: formatWhen(dues.value[0]) }, dues.value.length);
      } else {
        if (request.mode === "commit") {
          await queueVM.scheduleCommit(request.plan, at);
          request.queued?.();
        }
        text = t("dialogs.schedule.queuedCommit", { n: commits.length, branch: onBranches.join(", "), when: formatWhen(at) }, commits.length);
        // The message went with it.
        useChangesVM().clearMessage();
      }
      close();
      useNoticesStore().say(text);
    });
  }

  return reactive({
    outgoing,
    mode,
    branch,
    commits,
    onBranches,
    leaving,
    title,
    busy,
    error,
    start,
    wrong: form.wrong,
    source,
    loading,
    spacing,
    every,
    unit,
    dailyAt,
    skipWeekends,
    failing,
    failed,
    allowFailing,
    dues,
    canQueue,
    close,
    queue,
  });
}

const context = dialogContext<ReturnType<typeof create>>("schedule");
export const provideSchedule = (request: DialogRequest<"schedule">) => context.provide(create(request));
export const useSchedule = context.use;
