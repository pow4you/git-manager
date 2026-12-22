import { computed, onBeforeUnmount, onMounted, reactive, ref, watch } from "vue";
import type { OperationState, Plan, PlanCommit, Receipt, Step, StepAction, StepConflict } from "@/api";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { dialogContext, dialogTask } from "../shared/dialogContext";
import { typedText } from "../shared/typedText";
import { newest } from "@/newest";
import { errorText } from "@/format";
import { useRewriteVM } from "@/viewmodels/rewrite";
import { useBranchesVM } from "@/viewmodels/branches";
import { useRepositoriesVM } from "@/viewmodels/repositories";

export interface ReshapeRow extends PlanCommit {
  action: StepAction;
  /** Message as edited in the dialog. */
  draft: string;
  /** The user typed in the message box; stop filling it automatically. */
  touched: boolean;
}

export const ACTIONS: StepAction[] = ["pick", "reword", "squash", "split", "drop"];

/**
 * Reshape a branch: an interactive rebase as a list of its commits, oldest first, each kept,
 * reworded, squashed into the previous one, split or dropped, in any order. `preset` comes from
 * the commit menu's shortcuts (Reword, Squash into previous, Drop) or from dragging a commit in
 * the graph (a new order, oldest first).
 */
function create(request: DialogRequest<"reshape">) {
  const repoPath = useRepositoriesVM().current?.path ?? "";
  const { base, preset } = request;
  const dialogs = useDialogsStore();
  const close = () => dialogs.close(request);

  /** A split stops the rebase so the commit can be redone in parts in Changes. */
  function applied(state: OperationState) {
    close();
    useRewriteVM().afterOperation(state);
  }

  const plan = ref<Plan | null>(null);
  const rows = ref<ReshapeRow[]>([]);
  const loading = ref(true);
  const { busy, error, run } = dialogTask();

  // A message belongs to its place on the board (a squash, a new order), so the board is kept
  // with it. Another shortcut opens another board.
  const kept = typedText<Pick<ReshapeRow, "hash" | "action" | "draft" | "touched">[]>(
    "reshape",
    repoPath,
    useBranchesVM().branchInfo?.head ?? null,
    base,
    preset && JSON.stringify(preset),
  );
  kept.follow(() =>
    rows.value.some((r) => r.touched && r.draft.trim() !== r.message.trim())
      ? rows.value.map(({ hash, action, draft, touched }) => ({ hash, action, draft, touched }))
      : null,
  );

  /** The commits as they are, with what the shortcut asked for. */
  function fresh(p: Plan): ReshapeRow[] {
    const list = p.commits.map((c): ReshapeRow => ({
      ...c,
      action: (c.hash === preset?.hash && preset.action) || "pick",
      draft: c.message,
      touched: false,
    }));
    const order = preset?.order;
    if (!order) return list;
    const at = (h: string) => (order.includes(h) ? order.indexOf(h) : order.length);
    return list.sort((a, b) => at(a.hash) - at(b.hash));
  }

  /** The board as it was left; null when the branch has other commits now. */
  function asLeft(p: Plan): ReshapeRow[] | null {
    const byHash = new Map(p.commits.map((c) => [c.hash, c]));
    if (kept.saved?.length !== byHash.size || !kept.saved.every((r) => byHash.has(r.hash))) return null;
    return kept.saved.map((r) => ({ ...byHash.get(r.hash)!, ...r }));
  }

  function startOver() {
    kept.restored.value = false;
    if (plan.value) rows.value = fresh(plan.value);
  }

  onMounted(async () => {
    try {
      const p = await useRewriteVM().loadReshape(repoPath, base);
      plan.value = p;
      const left = asLeft(p);
      kept.restored.value = !!left;
      rows.value = left ?? fresh(p);
    } catch (e) {
      error.value = errorText(e);
    } finally {
      loading.value = false;
    }
  });

  /** Index of the commit each row would be squashed into, or null. */
  function leaderOf(i: number): number | null {
    for (let j = i - 1; j >= 0; j--) {
      const a = rows.value[j].action;
      if (a === "drop") continue;
      if (a === "squash") continue;
      return j;
    }
    return null;
  }

  /** Rows squashed into row i. */
  function squashedInto(i: number): ReshapeRow[] {
    const out: ReshapeRow[] = [];
    for (let j = i + 1; j < rows.value.length; j++) {
      const a = rows.value[j].action;
      if (a === "drop") continue;
      if (a !== "squash") break;
      out.push(rows.value[j]);
    }
    return out;
  }

  const problems = computed(() => {
    const list: string[] = [];
    rows.value.forEach((r, i) => {
      if (r.action !== "squash") return;
      const lead = leaderOf(i);
      if (lead === null) list.push(t("dialogs.reshape.noLeader", { subject: r.subject }));
      else if (rows.value[lead].action === "split") list.push(t("dialogs.reshape.intoSplit", { subject: r.subject }));
    });
    if (rows.value.length && rows.value.every((r) => r.action === "drop")) list.push(t("dialogs.reshape.dropAll"));
    return list;
  });

  function showsMessage(i: number): boolean {
    const r = rows.value[i];
    if (r.action === "reword") return true;
    return r.action === "pick" && squashedInto(i).length > 0;
  }

  // Fill the message of a squash group with all its messages until the user edits it.
  watch(
    () => rows.value.map((r) => r.action + r.hash).join(),
    () => {
      rows.value.forEach((r, i) => {
        if (r.touched) return;
        const extra = r.action === "pick" || r.action === "reword" ? squashedInto(i) : [];
        r.draft = [r.message, ...extra.map((x) => x.message)].join("\n\n");
      });
    },
  );

  const reordered = computed(() => rows.value.some((r, i) => r.hash !== plan.value?.commits[i]?.hash));
  const isEdited = (r: ReshapeRow) => r.touched && r.draft.trim() !== r.message.trim();
  const edited = computed(() => rows.value.some(isEdited));
  const changed = computed(() => reordered.value || rows.value.some((r) => r.action !== "pick") || edited.value);

  const summary = computed(() => {
    const parts: string[] = [];
    const count = (a: StepAction) => rows.value.filter((r) => r.action === a).length;
    if (reordered.value) parts.push(t("dialogs.reshape.summary.reordered"));
    if (count("reword")) parts.push(t("dialogs.reshape.summary.reworded", { n: count("reword") }));
    if (count("squash")) parts.push(t("dialogs.reshape.summary.squashed", { n: count("squash") }));
    if (count("split")) parts.push(t("dialogs.reshape.summary.split", { n: count("split") }));
    if (count("drop")) parts.push(t("dialogs.reshape.summary.dropped", { n: count("drop") }));
    if (edited.value && !count("reword")) parts.push(t("dialogs.reshape.summary.messageEdited"));
    return parts.length ? t("dialogs.reshape.summary.changes", { list: parts.join(", ") }) : t("dialogs.reshape.summary.none");
  });

  function move(from: number, to: number) {
    if (to < 0 || to >= rows.value.length || from === to) return;
    const list = [...rows.value];
    const [r] = list.splice(from, 1);
    list.splice(to, 0, r);
    rows.value = list;
  }

  /** The row with this hash takes position `to`. */
  function moveHash(hash: string, to: number) {
    const from = rows.value.findIndex((r) => r.hash === hash);
    if (from >= 0) move(from, to);
  }

  function steps(): Step[] {
    return rows.value.map((r, i) => {
      let message: string | null = null;
      if ((r.action === "pick" || r.action === "reword") && (showsMessage(i) || r.touched)) {
        if (r.draft.trim() !== r.message.trim() || squashedInto(i).length) message = r.draft;
      }
      return { hash: r.hash, action: r.action, message };
    });
  }

  // Conflict check before acting: the steps run in memory after every change to the board, and
  // the first one that would stop is marked. Later answers win over earlier ones; a failed check
  // only loses the mark.
  const stop = ref<StepConflict | null>(null);
  /** What Apply rewrites, and what keeps the old commits; the last one stays until the next is read. */
  const receipt = ref<Receipt | null>(null);
  /** A check is waiting or running; Apply waits for it so the mark is never stale. */
  const checking = ref(false);
  const checks = newest();
  let timer: ReturnType<typeof setTimeout> | undefined;
  watch(
    // An edited message rewrites its commit too.
    () => [plan.value?.base, rows.value.map((r) => r.action + r.hash + (isEdited(r) ? "*" : "")).join()],
    () => {
      clearTimeout(timer);
      const base = plan.value?.base;
      const n = checks.begin();
      if (!base || !changed.value) {
        stop.value = null;
        receipt.value = null;
        checking.value = false;
        return;
      }
      checking.value = true;
      timer = setTimeout(async () => {
        const list = steps();
        void useRewriteVM()
          .reshapeReceipt(repoPath, base, list)
          .catch(() => null)
          .then((r) => n() && (receipt.value = r));
        const found = await useRewriteVM().checkReshape(repoPath, base, list).catch(() => null);
        if (!n()) return;
        stop.value = found;
        checking.value = false;
      }, 250);
    },
  );
  onBeforeUnmount(() => clearTimeout(timer));

  const canApply = computed(() => !busy.value && !checking.value && !!plan.value && changed.value && problems.value.length === 0);

  async function apply() {
    const p = plan.value;
    if (!p) return;
    await run(async () => {
      const { branch, base: onto } = p;
      const state = await useRewriteVM().applyReshape(repoPath, branch, onto, steps(), t("dialogs.reshape.undoLabel", { branch }));
      kept.used();
      applied(state);
    });
  }

  return reactive({
    plan,
    rows,
    loading,
    busy,
    error,
    problems,
    stop,
    receipt,
    summary,
    canApply,
    showsMessage,
    move,
    moveHash,
    apply,
    restored: kept.restored,
    startOver,
    close,
  });
}

const context = dialogContext<ReturnType<typeof create>>("reshape");
export const provideReshape = (request: DialogRequest<"reshape">) => context.provide(create(request));
export const useReshape = context.use;
