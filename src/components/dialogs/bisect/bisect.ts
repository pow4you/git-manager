import { computed, onMounted, onUnmounted, reactive, ref } from "vue";
import type { BisectMarks, BisectStep, CheckEvent, CommitCheck } from "@/gateway/runs";
import { errorText, shortSha } from "@/format";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { useUiStore } from "@/stores/ui";
import { useAppVM } from "@/viewmodels/app";
import { useHistoryVM } from "@/viewmodels/history";
import { useRepositoriesVM } from "@/viewmodels/repositories";
import { useRunsVM } from "@/viewmodels/runs";
import { useStacksVM } from "@/viewmodels/stacks";
import { commandGuard } from "../shared/commandGuard";
import { dialogTask } from "../shared/dialogContext";
import { formCheck } from "../shared/formCheck";

const SHOWN = 60_000;

/** Find the first bad commit: a good and a bad one, then a command or the user marks the commits
 * git picks until one is certain. The marks are kept, so the dialog can be closed to try a commit. */
export function useBisect(request: DialogRequest<"bisect">) {
  const runs = useRunsVM();
  const history = useHistoryVM();
  const repo = useRepositoriesVM().current?.path ?? "";

  const asked = !!(request.good || request.bad);
  const before = asked ? null : runs.bisect(repo);
  const good = ref(request.good ?? "");
  const bad = ref(request.bad ?? "HEAD");
  const by = ref<"command" | "hand">("command");
  const command = ref(runs.lastCommand(repo));
  const step = ref<BisectStep | null>(null);
  /** Marks before each one the user made, newest last. */
  const earlier = ref<BisectMarks[]>([]);
  const output = ref("");
  /** What the command said about the commits it tried, in order. */
  const tried = ref<Pick<CommitCheck, "hash" | "state">[]>([]);
  const running = ref(false);
  const stopped = ref(false);
  const { busy, error, run: task } = dialogTask();

  const marksOf = (s: BisectStep): BisectMarks => ({ good: s.good, bad: s.bad, skipped: s.skipped });
  const start = (): BisectMarks => ({ good: [good.value.trim()], bad: bad.value.trim(), skipped: [] });

  /** Selects a commit in History, behind the dialog. */
  async function show(hash: string) {
    useUiStore().show("history");
    await history.loadUntil(hash);
    history.selectAndReveal(hash);
  }
  function arrived(s: BisectStep) {
    step.value = s;
    // Done, or something to go on with later.
    runs.keepBisect(repo, s.found ? null : marksOf(s));
    const at = s.found ?? s.next;
    if (at) void show(at.hash);
  }

  const ask = (marks: BisectMarks) => task(async () => arrived(await runs.bisectStep(repo, marks)));
  onMounted(async () => {
    if (!before) return;
    by.value = "hand";
    if (!(await ask(before))) runs.keepBisect(repo, null);
  });

  function heard(e: CheckEvent) {
    if (e.type === "started") output.value = "";
    else if (e.type === "printed") output.value = (output.value + e.text).slice(-SHOWN);
    else tried.value = [...tried.value, { hash: e.check.hash, state: e.check.state }];
  }

  /** Starts the search the chosen way. */
  async function begin() {
    await guard.look();
    if (!canBegin.value || !form.passes()) return;
    if (by.value === "hand") {
      earlier.value = [];
      await ask(start());
      return;
    }
    if (!(await guard.agreed())) return;
    running.value = true;
    stopped.value = false;
    tried.value = [];
    output.value = "";
    await task(async () => {
      try {
        arrived(await runs.bisectRun(repo, start(), command.value.trim(), heard));
      } catch (e) {
        if (errorText(e) !== "Stopped.") throw e;
        stopped.value = true;
      }
    });
    running.value = false;
    void useStacksVM().loadChecks();
  }

  /** The user's verdict on the commit that is up. */
  async function mark(as: "good" | "bad" | "skip") {
    const s = step.value;
    if (!s?.next || busy.value) return;
    const marks = marksOf(s);
    const hash = s.next.hash;
    const next = as === "bad" ? { ...marks, bad: hash } : as === "good" ? { ...marks, good: [...marks.good, hash] } : { ...marks, skipped: [...marks.skipped, hash] };
    if (await ask(next)) earlier.value = [...earlier.value, marks];
  }
  async function back() {
    const last = earlier.value[earlier.value.length - 1];
    if (last && (await ask(last))) earlier.value = earlier.value.slice(0, -1);
  }
  function startOver() {
    runs.keepBisect(repo, null);
    if (step.value) {
      good.value = shortSha(step.value.good[0]);
      bad.value = shortSha(step.value.bad);
    }
    step.value = null;
    earlier.value = [];
  }

  /** Puts the commit's files in the app's folder and opens that. */
  const openFiles = () =>
    task(async () => {
      if (step.value?.next) await useAppVM().openFolder(await runs.bisectFiles(repo, step.value.next.hash));
    });

  const guard = commandGuard(repo, command, () => bad.value.trim() || "HEAD", task);
  const canBegin = computed(() => !busy.value);
  const form = formCheck((asked) => ({
    good: asked && !good.value.trim() && t("common.needed"),
    bad: asked && !bad.value.trim() && t("common.needed"),
    command: by.value === "command" && (guard.refused.value || (asked && !command.value.trim() && t("common.needed"))),
  }));
  const status = computed(() => {
    const last = tried.value[tried.value.length - 1];
    return last ? t("dialogs.bisect.tried", { sha: shortSha(last.hash), state: t(`dialogs.checkStack.${last.state}`) }, tried.value.length) : t("dialogs.runCommand.running");
  });

  const stop = () => void runs.stop(repo);
  const close = () => {
    if (!running.value) useDialogsStore().close(request);
  };
  onUnmounted(() => {
    if (running.value) stop();
  });

  return reactive({
    wrong: form.wrong, guard: guard.shown, good, bad, by, command, step, earlier, output, running, stopped, busy, error, canBegin, status, begin, mark, back, startOver, openFiles, stop, close });
}
