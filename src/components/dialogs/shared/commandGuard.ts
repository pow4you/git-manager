import { SquareTerminalIcon } from "@lucide/vue";
import type { Ref } from "vue";
import { computed, reactive, ref, watch } from "vue";
import type { CommandJudgement } from "@/gateway/runs";
import { t } from "@/i18n";
import { useDialogsStore } from "@/stores/dialogs";
import { useAppVM } from "@/viewmodels/app";
import { useRunsVM } from "@/viewmodels/runs";

/**
 * What the backend says about the command in a field. `refused` says why it never runs; `warns`:
 * it can change something, so `agreed` asks first, unless it is the one that ran last in this repository.
 * Either way there is a terminal instead: it opens where the command would run, in the app's folder
 * with the files of `commit`, not in the user's own.
 */
export function commandGuard(repo: string, command: Ref<string>, commit: () => string, task: (action: () => Promise<void>) => Promise<unknown>) {
  const runs = useRunsVM();
  const judged = ref<(CommandJudgement & { command: string }) | null>(null);

  /** Looks at the command as it is now; what was typed since wins over a late answer. */
  async function look() {
    const asked = command.value.trim();
    if (judged.value?.command === asked) return;
    const answer = asked ? await runs.judge(asked) : null;
    if (command.value.trim() === asked) judged.value = answer && { ...answer, command: asked };
  }
  watch(command, () => void look(), { immediate: true });

  const refused = computed(() => judged.value?.verdict === "refused" && judged.value.why);
  const warns = computed(() => judged.value?.verdict === "asks");

  const openTerminal = () => task(async () => useAppVM().openInTerminal(await runs.bisectFiles(repo, commit())));

  async function agreed(): Promise<boolean> {
    const asked = command.value.trim();
    if (!warns.value || runs.lastCommand(repo) === asked) return true;
    const answer = await useDialogsStore().choose({
      title: t("dialogs.runCommand.askTitle"),
      message: t("dialogs.runCommand.askMessage"),
      command: asked,
      confirmLabel: t("dialogs.runCommand.run"),
      other: t("dialogs.runCommand.terminal"),
      otherIcon: SquareTerminalIcon,
    });
    if (answer === "other") await openTerminal();
    return answer === true && command.value.trim() === asked;
  }
  /** What the field shows. */
  const shown = reactive({ warns, refused: computed(() => !!refused.value), openTerminal });
  return { look, refused, shown, agreed };
}
