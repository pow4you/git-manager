import { computed, onMounted, reactive, ref, watch } from "vue";
import type { GroupPreview, PlanCommit, ResplitSource } from "@/api";
import { freeName } from "@/branchNames";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { useNoticesStore } from "@/stores/notices";
import { dialogContext, dialogTask } from "../shared/dialogContext";
import { newest } from "@/newest";
import { useChangesVM } from "@/viewmodels/changes";
import { useBranchesVM } from "@/viewmodels/branches";
import { errorText, shortSha } from "@/format";
import { useRewriteVM } from "@/viewmodels/rewrite";
import { useRepositoriesVM } from "@/viewmodels/repositories";

export interface Column {
  id: number;
  name: string;
  commits: string[];
}

/** A commit with its place on the source branch, oldest first. */
export type BoardCommit = PlanCommit & { index: number };

/** Where a card can go: a column, off every branch, or a new column. */
export type MoveTarget = number | "out" | "new";

/**
 * Resplit a branch into new branches: a board with a column per new branch and one for the
 * commits left out, checked as it changes; what happens to the source branch; and Create. It opens
 * with every commit left out: sorting them is up to the user, or to Suggest branches.
 */
function create(request: DialogRequest<"resplit">) {
  const repoPath = useRepositoriesVM().current?.path ?? "";
  const branch = request.branch;
  // The host only opens this dialog while the branches are loaded.
  const info = computed(() => useBranchesVM().branchInfo!);
  /** Where "Merge each new branch" merges: the layout's start branch, else the default branch. */
  const mergeInto = computed(() => useBranchesVM().roles?.startFrom ?? null);
  /** The branch is protected by its layout, so moving the commits off it is offered. */
  const protectedBranch = computed(() => !!useBranchesVM().roles?.protected.has(branch));
  const dialogs = useDialogsStore();
  const close = () => dialogs.close(request);
  function created(message: string) {
    close();
    useNoticesStore().say(message);
  }

  const source = ref<ResplitSource | null>(null);
  const baseRef = ref<string | null>(null);
  const columns = ref<Column[]>([]);
  const previews = ref<Map<number, GroupPreview>>(new Map());
  const checking = ref(false);
  const loading = ref(true);
  const { busy, error, run } = dialogTask();
  const deleteSource = ref(false);
  /** Move the commits off the source branch: it goes back to where it left the base. Asked for
   * from the start for commits that landed on a protected branch; see `moving`. */
  const moveOffSource = ref(!!request.moveOff);
  /** Merge each new branch into the default branch afterwards. */
  const mergeAfter = ref(false);
  /** The new branches become child branches of this one, which is rebuilt as a merge of each;
   * see `nesting`. */
  const asChildren = ref(!!request.intoChildren);
  const mergeTarget = computed(() => {
    const d = mergeInto.value ?? info.value.defaultBranch;
    return d && d !== branch ? d : null;
  });
  const mergeTitle = computed(() => {
    const target = mergeTarget.value;
    if (!target) return t("dialogs.resplit.noMergeTarget");
    const where = info.value.head === target ? t("dialogs.resplit.mergeHere", { target }) : t("dialogs.resplit.mergeInMemory", { target });
    return t("dialogs.resplit.mergeTitle", { target, where });
  });
  let nextId = 1;

  const baseOptions = computed(() => {
    const list = [info.value.defaultRemoteBranch, info.value.defaultBranch].filter((b): b is string => !!b);
    if (source.value && !list.includes(source.value.baseRef)) list.unshift(source.value.baseRef);
    return [...new Set(list)];
  });

  /** A commit given as the base (HEAD before the splitter ran) reads as that, not as a hash. */
  function baseLabel(ref: string): string {
    return /^[0-9a-f]{40}$/.test(ref) ? t("dialogs.resplit.baseBefore", { branch }) : ref;
  }

  const existing = computed(() => new Set(info.value.branches.filter((b) => b.kind === "local").map((b) => b.branch)));

  /** The naming rule's name for a commit (computed by the backend when the board loads). */
  function nameOf(hash: string): string {
    const s = source.value;
    const i = s?.commits.findIndex((c) => c.hash === hash) ?? -1;
    return (s && i >= 0 ? s.names[i] : null) ?? "branch";
  }

  function uniqueName(wanted: string, taken: Set<string>): string {
    const name = freeName(wanted, [...existing.value, ...taken]);
    taken.add(name);
    return name;
  }

  async function load(base: string | null) {
    loading.value = true;
    error.value = null;
    try {
      const s = await useRewriteVM().loadResplit(repoPath, branch, base);
      source.value = s;
      baseRef.value = s.baseRef;
      columns.value = [];
      if (request.sorted) await suggestBranches();
    } catch (e) {
      error.value = errorText(e);
    } finally {
      loading.value = false;
    }
  }

  function onePerCommit() {
    const s = source.value;
    if (!s) return;
    const taken = new Set<string>();
    columns.value = s.commits.map((c) => ({ id: nextId++, name: uniqueName(nameOf(c.hash), taken), commits: [c.hash] }));
  }

  /** Where the new branches start; the default branch when not given. */
  onMounted(() => load(request.base ?? null));

  const byHash = computed(() => new Map((source.value?.commits ?? []).map((c, i) => [c.hash, { ...c, index: i }])));

  function commitsOf(col: Column): BoardCommit[] {
    return col.commits
      .map((h) => byHash.value.get(h))
      .filter((c): c is BoardCommit => !!c)
      .sort((a, b) => a.index - b.index);
  }

  const unassigned = computed(() => {
    const used = new Set(columns.value.flatMap((c) => c.commits));
    return (source.value?.commits ?? []).filter((c) => !used.has(c.hash));
  });

  function moveTo(hash: string, target: MoveTarget) {
    for (const col of columns.value) col.commits = col.commits.filter((h) => h !== hash);
    if (target === "out") return;
    if (target === "new") {
      const taken = new Set(columns.value.map((x) => x.name));
      columns.value.push({ id: nextId++, name: uniqueName(nameOf(hash), taken), commits: [hash] });
      return;
    }
    columns.value.find((c) => c.id === target)?.commits.push(hash);
  }

  /** Changes with the branch names, so the Move to... selects are rebuilt: a select keeps the
   * width of its longest option even after that option is renamed to something shorter. */
  const moveKey = computed(() => columns.value.map((c) => `${c.id}:${c.name}`).join("|"));

  function addColumn() {
    const taken = new Set(columns.value.map((x) => x.name));
    columns.value.push({ id: nextId++, name: uniqueName("new-branch", taken), commits: [] });
  }

  const suggesting = ref(false);

  /** Fill the board from the commits' dependencies; nothing is created until Create. */
  async function suggestBranches() {
    if (!source.value) return;
    suggesting.value = true;
    error.value = null;
    try {
      const groups = await useChangesVM().plan.suggestBranches(
        repoPath,
        source.value.commits.map((c) => c.hash),
      );
      if (!groups) return;
      const taken = new Set<string>();
      columns.value = groups.map((g) => ({ id: nextId++, name: uniqueName(g.name, taken), commits: g.commits }));
    } catch (e) {
      error.value = errorText(e);
    } finally {
      suggesting.value = false;
    }
  }

  function removeColumn(id: number) {
    columns.value = columns.value.filter((c) => c.id !== id);
  }

  const filled = computed(() => columns.value.filter((c) => c.commits.length > 0));

  // Re-check the board shortly after every change.
  let timer: ReturnType<typeof setTimeout> | undefined;
  const token = newest();
  watch(
    () => [baseRef.value, JSON.stringify(columns.value.map((c) => [c.name, c.commits]))],
    () => {
      clearTimeout(timer);
      if (!source.value || !baseRef.value) return;
      if (!filled.value.length) {
        token.begin();
        previews.value = new Map();
        checking.value = false;
        return;
      }
      checking.value = true;
      timer = setTimeout(async () => {
        const mine = token.begin();
        const cols = filled.value;
        try {
          const res = await useRewriteVM().previewResplit(
            repoPath,
            branch,
            baseRef.value!,
            cols.map((c) => ({ name: c.name, commits: c.commits })),
          );
          if (!mine()) return;
          previews.value = new Map(cols.map((c, i) => [c.id, res[i]]));
          error.value = null;
        } catch (e) {
          if (mine()) error.value = errorText(e);
        } finally {
          if (mine()) checking.value = false;
        }
      }, 250);
    },
  );

  const problems = computed(() => filled.value.some((c) => previews.value.get(c.id)?.problem || previews.value.get(c.id)?.conflict));

  const canDelete = computed(
    () => !!source.value && !source.value.checkedOut && unassigned.value.length === 0 && !moveOffSource.value && !asChildren.value,
  );
  const canChildren = computed(() => !!source.value && unassigned.value.length === 0);
  /** Both need every commit on a branch. Asked for earlier, they wait until that is so. */
  const nesting = computed({ get: () => asChildren.value && canChildren.value, set: (on) => (asChildren.value = on) });
  const moving = computed({ get: () => moveOffSource.value && canMoveOff.value, set: (on) => (moveOffSource.value = on) });
  watch(asChildren, (on) => {
    if (on) moveOffSource.value = false;
  });
  const theBase = () => baseRef.value ?? t("dialogs.resplit.theBase");
  const childrenTitle = computed(() =>
    unassigned.value.length
      ? t("dialogs.resplit.childrenLeftOut", { branch })
      : t("dialogs.resplit.childrenTitle", { branch, base: theBase() }),
  );
  watch(canDelete, (ok) => {
    if (!ok) deleteSource.value = false;
  });

  const offerMoveOff = computed(() => protectedBranch.value || !!request.moveOff);
  const canMoveOff = computed(() => !!source.value && unassigned.value.length === 0 && !deleteSource.value && !asChildren.value);
  const moveOffTitle = computed(() => {
    if (unassigned.value.length) return t("dialogs.resplit.moveOffLeftOut", { branch });
    const s = source.value;
    const parts = [
      s
        ? t("dialogs.resplit.moveOffBackAt", { branch, base: theBase(), hash: shortSha(s.base), subject: s.baseSubject })
        : t("dialogs.resplit.moveOffBack", { branch, base: theBase() }),
    ];
    if (s?.checkedOut) parts.push(t("dialogs.resplit.moveOffFiles"));
    parts.push(t("dialogs.resplit.moveOffRefused"));
    return parts.join(" ");
  });
  // Merging the branches back into the branch they are moved off would undo the move.
  const canMerge = computed(() => !!mergeTarget.value && !nesting.value && !(moving.value && mergeTarget.value === branch));
  watch(canMerge, (ok) => {
    if (!ok) mergeAfter.value = false;
  });

  const deleteTitle = computed(() => {
    if (source.value?.checkedOut) return t("dialogs.resplit.deleteCheckedOut", { branch });
    if (unassigned.value.length) return t("dialogs.resplit.deleteLeftOut");
    return t("dialogs.resplit.deleteTitle", { branch });
  });

  async function submit() {
    const s = source.value;
    const base = baseRef.value;
    if (!s || !base) return;
    await run(async () => {
      const msg = await useRewriteVM().createResplit(
        repoPath,
        branch,
        base,
        s.base,
        filled.value.map((c) => ({ name: c.name.trim(), commits: c.commits })),
        deleteSource.value,
        mergeAfter.value && canMerge.value ? mergeTarget.value : null,
        moving.value,
        nesting.value,
      );
      created(msg);
    });
  }

  return reactive({
    branch,
    source,
    baseRef,
    columns,
    previews,
    checking,
    loading,
    busy,
    error,
    deleteSource,
    moving,
    mergeAfter,
    nesting,
    mergeTarget,
    mergeTitle,
    baseOptions,
    baseLabel,
    commitsOf,
    unassigned,
    moveTo,
    moveKey,
    addColumn,
    suggesting,
    suggestBranches,
    onePerCommit,
    removeColumn,
    filled,
    problems,
    canDelete,
    canChildren,
    childrenTitle,
    offerMoveOff,
    canMoveOff,
    moveOffTitle,
    canMerge,
    deleteTitle,
    load,
    close,
    submit,
  });
}

const context = dialogContext<ReturnType<typeof create>>("resplit");
export const provideResplit = (request: DialogRequest<"resplit">) => context.provide(create(request));
export const useResplit = context.use;
