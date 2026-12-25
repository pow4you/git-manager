import { computed, onBeforeUnmount, onMounted, reactive, ref, watch } from "vue";
import type { OperationState, Plan, PlanCommit, Receipt, Step, StepAction, StepConflict } from "@/api";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { dialogContext, dialogTask } from "../shared/dialogContext";
import { typedText } from "../shared/typedText";
import { newest } from "@/newest";
import { errorText } from "@/format";
import { useSyncVM } from "@/viewmodels/sync";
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

/** How many more commits Show earlier commits brings. */
const EARLIER = 5;

/** What stays of a board that was closed: its oldest commit and its rows. */
interface Left {
  from: string;
  rows: Pick<ReshapeRow, "hash" | "action" | "draft" | "touched">[];
}

/**
 * Reshape a branch: an interactive rebase as a list of its commits, each kept, reworded, squashed
 * into the previous one, split or dropped, in any order. `rows` are oldest first, like the rebase;
 * the board shows them the other way round, like History. `preset` comes from
 * the commit menu's shortcuts (Reword, Squash into previous, Drop) or from dragging a commit in
 * the graph (a new order, oldest first).
 */
function create(request: DialogRequest<"reshape">) {
  const repoPath = useRepositoriesVM().current?.path ?? "";
  const { from, preset } = request;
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
  const kept = typedText<Left>(
    "reshape",
    repoPath,
    useBranchesVM().branchInfo?.head ?? null,
    from,
    preset && JSON.stringify(preset),
  );
  kept.follow(() =>
    rows.value.some(isEdited)
      ? {
          from: plan.value?.commits[0]?.hash ?? "",
          rows: rows.value.map(({ hash, action, draft, touched }) => ({ hash, action, draft, touched })),
        }
      : null,
  );

  const asRow = (c: PlanCommit): ReshapeRow => ({
    ...c,
    action: (c.hash === preset?.hash && preset.action) || "pick",
    draft: c.message,
    touched: false,
  });

  /** The commits as they are, with what the shortcut asked for. */
  function fresh(p: Plan): ReshapeRow[] {
    const list = p.commits.map(asRow);
    const order = preset?.order;
    if (!order) return list;
    const at = (h: string) => (order.includes(h) ? order.indexOf(h) : order.length);
    return list.sort((a, b) => at(a.hash) - at(b.hash));
  }

  /** The board as it was left, with the earlier commits it showed; null when the branch has other
   * commits now. */
  async function asLeft(p: Plan): Promise<{ plan: Plan; rows: ReshapeRow[] } | null> {
    const saved = kept.saved;
    if (!saved?.rows) return null;
    const same = saved.from === p.commits[0]?.hash ? p : await useRewriteVM().loadReshape(repoPath, saved.from).catch(() => null);
    if (!same) return null;
    const byHash = new Map(same.commits.map((c) => [c.hash, c]));
    if (saved.rows.length !== byHash.size || !saved.rows.every((r) => byHash.has(r.hash))) return null;
    return { plan: same, rows: saved.rows.map((r) => ({ ...byHash.get(r.hash)!, ...r })) };
  }

  function startOver() {
    kept.restored.value = false;
    if (plan.value) rows.value = fresh(plan.value);
  }

  onMounted(async () => {
    try {
      const p = await useRewriteVM().loadReshape(repoPath, from);
      const left = await asLeft(p);
      plan.value = left?.plan ?? p;
      kept.restored.value = !!left;
      rows.value = left?.rows ?? fresh(p);
    } catch (e) {
      error.value = errorText(e);
    } finally {
      loading.value = false;
    }
  });

  const fetching = ref(false);
  /** Adds the commits before the board's oldest one; what was done to the others stays. */
  async function showEarlier() {
    const p = plan.value;
    if (!p || fetching.value) return;
    fetching.value = true;
    error.value = null;
    try {
      const more = await useRewriteVM().loadReshape(repoPath, p.commits[0]?.hash ?? from, EARLIER);
      const known = new Set(p.commits.map((c) => c.hash));
      rows.value = [...more.commits.filter((c) => !known.has(c.hash)).map(asRow), ...rows.value];
      plan.value = { ...more, missing: p.missing, branches: p.branches };
    } catch (e) {
      error.value = errorText(e);
    } finally {
      fetching.value = false;
    }
  }

  /** Switches to another branch and opens the board there. */
  function goTo(branch: string) {
    close();
    void useRewriteVM().reshapeOn(branch, from);
  }

  /** The commit of "Reshape from here", when it is on the board; null for the branch, or for one
   * thing done to a commit (a preset). */
  const start = computed(() => (preset ? null : (rows.value.find((r) => r.hash === from) ?? null)));

  const isPushed = (r: ReshapeRow) => !!plan.value?.pushed.includes(r.hash);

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

  /** The commit that row i goes into, or would. */
  function into(i: number): ReshapeRow | null {
    const lead = leaderOf(i);
    return lead === null ? null : rows.value[lead];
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
  /** Its message was changed and is open: closed again (the pencil pressed twice), it does not count. */
  function isEdited(r: ReshapeRow): boolean {
    return r.touched && r.draft.trim() !== r.message.trim() && showsMessage(rows.value.indexOf(r));
  }
  const edited = computed(() => rows.value.some(isEdited));
  /** What happens to a commit: opened to reword and left as it was, nothing. */
  const actionOf = (r: ReshapeRow): StepAction => (r.action === "reword" && !isEdited(r) ? "pick" : r.action);
  const changed = computed(() => reordered.value || rows.value.some((r) => actionOf(r) !== "pick") || edited.value);

  const summary = computed(() => {
    const parts: string[] = [];
    const count = (a: StepAction) => rows.value.filter((r) => actionOf(r) === a).length;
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
      if (showsMessage(i)) {
        if (r.draft.trim() !== r.message.trim() || squashedInto(i).length) message = r.draft;
      }
      return { hash: r.hash, action: actionOf(r), message };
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
    () => [plan.value?.base, rows.value.map((r) => actionOf(r) + r.hash + (isEdited(r) ? "*" : "")).join()],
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

  /** Uncommitted changes would stop it: they are asked about here, once there is something to apply. */
  const apply = () => useSyncVM().withCleanTree(t("operations.what.reshaping"), applyNow);

  async function applyNow() {
    const p = plan.value;
    if (!p) return false;
    return run(async () => {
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
    fetching,
    showEarlier,
    goTo,
    isPushed,
    start,
    into,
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
