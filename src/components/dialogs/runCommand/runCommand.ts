import { computed, onUnmounted, reactive, ref } from "vue";
import type { RunOutcome, RunProgress } from "@/gateway/runs";
import { errorText } from "@/format";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { useRepositoriesVM } from "@/viewmodels/repositories";
import { useRunsVM } from "@/viewmodels/runs";
import { commandGuard } from "../shared/commandGuard";
import { dialogTask } from "../shared/dialogContext";
import { formCheck } from "../shared/formCheck";

/** Characters of output shown; what came before goes. */
const SHOWN = 60_000;

/** Run a command on a commit: the command, what it prints while it runs, and how it ended. */
export function useRunCommand(request: DialogRequest<"runCommand">) {
  const runs = useRunsVM();
  const dialogs = useDialogsStore();
  const repo = useRepositoriesVM().current?.path ?? "";

  const command = ref(runs.lastCommand(repo));
  const output = ref("");
  const outcome = ref<RunOutcome | null>(null);
  const progress = ref<RunProgress | null>(null);
  const stopped = ref(false);
  /** The command runs, as opposed to its folder being deleted. */
  const running = ref(false);
  const { busy, error, run: task } = dialogTask();

  const guard = commandGuard(repo, command, () => request.hash, task);
  const canRun = computed(() => !busy.value);
  const form = formCheck((asked) => ({ command: guard.refused.value || (asked && !command.value.trim() && t("common.needed")) }));
  /** Which test file it is on, while it runs one at a time. */
  const status = computed(() => {
    const p = progress.value;
    return p?.tests ? t("dialogs.runCommand.onTest", { test: p.test, tests: p.tests }) : t("dialogs.runCommand.running");
  });
  const result = computed(() => {
    const o = outcome.value;
    if (!o) return "";
    const seconds = o.seconds.toFixed(1);
    if (o.passed) return t("dialogs.runCommand.passed", { seconds });
    return o.code === null ? t("dialogs.runCommand.ended", { seconds }) : t("dialogs.runCommand.failed", { seconds, code: o.code });
  });

  function show(p: RunProgress) {
    progress.value = p;
    output.value = (output.value + p.text).slice(-SHOWN);
  }

  async function run() {
    await guard.look();
    if (!canRun.value || !form.passes() || !(await guard.agreed())) return;
    output.value = "";
    outcome.value = null;
    progress.value = null;
    stopped.value = false;
    running.value = true;
    await task(async () => {
      try {
        outcome.value = await runs.run(repo, request.hash, command.value.trim(), show);
      } catch (e) {
        if (errorText(e) !== "Stopped.") throw e;
        stopped.value = true;
      }
    });
    running.value = false;
  }

  const stop = () => void runs.stop(repo);
  const deleteFolder = () => task(() => runs.deleteFolder(repo));
  const close = () => {
    if (!busy.value) dialogs.close(request);
  };
  // Another repository was opened: its dialogs go, and so does what they run.
  onUnmounted(() => {
    if (running.value) stop();
  });

  return reactive({ wrong: form.wrong, guard: guard.shown, command, output, outcome, stopped, running, busy, error, canRun, status, result, run, stop, deleteFolder, close });
}
