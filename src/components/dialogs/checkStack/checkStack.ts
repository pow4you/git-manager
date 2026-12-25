import { computed, onMounted, onUnmounted, reactive, ref } from "vue";
import type { CheckEvent, CommitCheck } from "@/gateway/runs";
import type { StackCommit } from "@/gateway/stacks";
import { errorText } from "@/format";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { useRepositoriesVM } from "@/viewmodels/repositories";
import { useRunsVM } from "@/viewmodels/runs";
import { useStacksVM } from "@/viewmodels/stacks";
import { commandGuard } from "../shared/commandGuard";
import { dialogTask } from "../shared/dialogContext";
import { formCheck } from "../shared/formCheck";

/** Characters of output kept per commit. */
const SHOWN = 60_000;

/** Check a stack: the command, how it went on each commit, and the output of the one looked at. */
export function useCheckStack(request: DialogRequest<"checkStack">) {
  const runs = useRunsVM();
  const stacks = useStacksVM();
  const repo = useRepositoriesVM().current?.path ?? "";

  const command = ref(runs.lastCommand(repo));
  const atOnce = ref("1");
  const again = ref(false);
  const commits = ref<StackCommit[]>([]);
  const loading = ref(true);
  /** What this dialog's runs said, by commit. */
  const results = ref<Record<string, CommitCheck>>({});
  const active = ref<string[]>([]);
  const output = ref<Record<string, string>>({});
  /** The commit whose output shows: the picked one, else the newest one, and at the end the first that failed. */
  const picked = ref<string | null>(null);
  const latest = ref<string | null>(null);
  const running = ref(false);
  const stopped = ref(false);
  const { busy, error, run: task } = dialogTask();

  onMounted(async () => {
    await task(async () => {
      commits.value = await stacks.commits(request.branch);
    });
    loading.value = false;
  });

  /** A result counts for the command in the field only. */
  const resultOf = (hash: string) => {
    const found = results.value[hash] ?? stacks.checkOf(hash);
    return found?.command === command.value.trim() ? found : null;
  };
  const stateOf = (hash: string) => (active.value.includes(hash) ? "running" : (resultOf(hash)?.state ?? "untested"));
  const looking = computed(() => picked.value ?? latest.value);
  const text = computed(() => (looking.value ? (output.value[looking.value] ?? resultOf(looking.value)?.output ?? "") : ""));
  const lookingAt = computed(() => commits.value.find((c) => c.hash === looking.value)?.subject ?? "");
  const summary = computed(() => {
    const count = (state: string) => commits.value.filter((c) => stateOf(c.hash) === state).length;
    return t("dialogs.checkStack.summary", { passed: count("passed"), failed: count("failed"), untested: commits.value.length - count("passed") - count("failed") });
  });
  const guard = commandGuard(repo, command, () => request.branch, task);
  const canRun = computed(() => !busy.value && commits.value.length > 0);
  const form = formCheck((asked) => ({ command: guard.refused.value || (asked && !command.value.trim() && t("common.needed")) }));

  function heard(e: CheckEvent) {
    if (e.type === "started") {
      active.value = [...active.value, e.hash];
      output.value[e.hash] = "";
      latest.value = e.hash;
    } else if (e.type === "printed") output.value[e.hash] = ((output.value[e.hash] ?? "") + e.text).slice(-SHOWN);
    else {
      active.value = active.value.filter((h) => h !== e.check.hash);
      results.value[e.check.hash] = e.check;
    }
  }

  async function run() {
    await guard.look();
    if (!canRun.value || !form.passes() || !(await guard.agreed())) return;
    running.value = true;
    stopped.value = false;
    picked.value = null;
    results.value = {};
    await task(async () => {
      try {
        const hashes = commits.value.map((c) => c.hash);
        const all = await runs.check(repo, hashes, command.value.trim(), { again: again.value, atOnce: Number(atOnce.value) }, heard);
        // Commits with a result from before are not heard of.
        results.value = Object.fromEntries(all.map((c) => [c.hash, c]));
        latest.value = all.find((c) => c.state === "failed")?.hash ?? latest.value;
      } catch (e) {
        if (errorText(e) !== "Stopped.") throw e;
        stopped.value = true;
      }
    });
    active.value = [];
    running.value = false;
    void stacks.loadChecks();
  }

  const stop = () => void runs.stop(repo);
  const pick = (hash: string) => (picked.value = hash);
  const close = () => {
    if (!running.value) useDialogsStore().close(request);
  };
  // Another repository was opened: its dialogs go, and so does what they run.
  onUnmounted(() => {
    if (running.value) stop();
  });

  return reactive({ wrong: form.wrong, guard: guard.shown, command, atOnce, again, commits, loading, running, stopped, busy, error, looking, lookingAt, text, summary, canRun, stateOf, run, stop, pick, close });
}
