import { computed, onMounted, reactive, ref, watch } from "vue";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { useNoticesStore } from "@/stores/notices";
import { dialogContext, dialogTask } from "../shared/dialogContext";
import { newest } from "@/newest";
import { useBranchesVM } from "@/viewmodels/branches";
import { shortSha } from "@/format";
import { useRepositoriesVM } from "@/viewmodels/repositories";
import { formCheck, useSettled } from "../shared/formCheck";
import { t } from "@/i18n";

/**
 * New branch (from the current branch, any branch, or a commit picked in the graph) and rename.
 * The name is checked live with git's own rules; existing names are flagged.
 */
function create(req: DialogRequest<"branch">) {
  const dialogs = useDialogsStore();
  const repositories = useRepositoriesVM();
  const { busy, error, run } = dialogTask();

  const mode = req.mode;
  /** Rename: the branch's current name. */
  const from = req.mode === "rename" ? req.from : "";
  /** Create: label for a commit start point, e.g. "abc1234 Add search". */
  const commitLabel = req.mode === "create" ? (req.commitLabel ?? "") : "";
  const isCommit = !!commitLabel;
  const path = repositories.current?.path ?? "";
  const current = computed(() => useBranchesVM().branchInfo?.head ?? null);
  /** Local and remote branch names to start from. */
  const branches = computed(() => [...useBranchesVM().localBranches, ...useBranchesVM().remoteBranchNames]);

  const name = ref(from);
  const start = ref((req.mode === "create" ? req.start : undefined) ?? current.value ?? branches.value[0] ?? "HEAD");
  const switchTo = ref(true);
  const parent = ref((req.mode === "create" ? req.parent : undefined) ?? "");
  // A child starts from its parent unless another start was picked.
  watch(parent, (p, old) => {
    if (p && !isCommit && (start.value === old || start.value === current.value)) start.value = p;
  });

  // A name from the commit subject, by the repository's naming rule, while nothing was typed yet.
  onMounted(async () => {
    if (req.mode !== "create" || !req.subject) return;
    const suggested = await useBranchesVM().nameFor(path, req.subject).catch(() => "");
    if (suggested && !name.value) name.value = suggested;
  });

  // Ask git after a short pause in typing; the newest answer wins.
  const problem = ref<string | null>(null);
  const checking = ref(false);
  let timer = 0;
  const token = newest();
  watch(
    name,
    (value) => {
      clearTimeout(timer);
      checking.value = true;
      const mine = token.begin();
      timer = window.setTimeout(async () => {
        const p = await useBranchesVM().nameProblem(path, value.trim(), mode === "rename" ? from : null).catch(() => null);
        if (!mine()) return;
        problem.value = value.trim() || mode === "rename" ? p : null;
        checking.value = false;
      }, 150);
    },
    { immediate: true },
  );

  const startOptions = computed(() => {
    const list = branches.value.filter((b) => b !== current.value);
    return current.value ? [current.value, ...list] : list;
  });
  const unchanged = computed(() => mode === "rename" && name.value.trim() === from);
  const settled = useSettled(checking);
  const form = formCheck((asked) => ({
    name: problem.value || (asked && !name.value.trim() && t("common.needed")) || (asked && unchanged.value && t("dialogs.branch.sameName")),
  }));

  const command = computed(() => {
    const n = name.value.trim() || "<name>";
    if (mode === "rename") return `git branch -m ${from} ${n}`;
    const s = isCommit ? shortSha(start.value) : start.value;
    return switchTo.value ? `git switch -c ${n} ${s}` : `git branch ${n} ${s}`;
  });

  const close = () => dialogs.close(req);
  async function submit() {
    if (busy.value || !(await settled()) || !form.passes()) return;
    await run(async () => {
      const n = name.value.trim();
      const msg =
        mode === "rename"
          ? await useBranchesVM().rename(path, from, n)
          : await useBranchesVM().create(path, n, start.value, switchTo.value, parent.value || null);
      close();
      useNoticesStore().say(msg);
    });
  }

  return reactive({
    busy,
    error,
    mode,
    from,
    commitLabel,
    isCommit,
    current,
    name,
    start,
    switchTo,
    parent,
    wrong: form.wrong,
    startOptions,
    command,
    close,
    submit,
  });
}

const context = dialogContext<ReturnType<typeof create>>("branch");
export const provideBranch = (request: DialogRequest<"branch">) => context.provide(create(request));
export const useBranch = context.use;
