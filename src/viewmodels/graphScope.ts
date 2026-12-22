// Part of the history view-model: what the graph shows: branches hidden from it, only this branch,
// the marks on its commits then, and the rows of other worktrees with changes. Built by
// `useHistoryVM` and read as `useHistoryVM().scope`. Kept per repository in the repo store.
import { computed, reactive, watch } from "vue";
import type { Branch } from "@/gateway/branches";
import type { GraphMarks, GraphShows, WorktreeRow } from "@/gateway/history";
import { hiddenBranches, refsOf } from "@/graphScope";
import { newest } from "@/newest";
import { useHistoryStore } from "@/stores/history";
import { useRepoStore } from "@/stores/repo";
import { useReposStore } from "@/stores/repos";
import { useWorktreesStore } from "@/stores/worktrees";

/** Both are the history view-model's: `reload` lays the graph out again, `askMarks` asks the backend. */
export function graphScope(reload: () => Promise<unknown>, askMarks: (path: string) => Promise<GraphMarks>) {
  const repo = useRepoStore();
  const repos = useReposStore();
  const history = useHistoryStore();
  const worktrees = useWorktreesStore();

  const path = () => repos.current?.path ?? "";
  const all = () => repo.branchInfo?.branches ?? [];

  // ── Hidden branches ──

  const hidden = computed(() => hiddenBranches(repo.hidden, all()));
  const hiddenRefs = computed(() => new Set(hidden.value.flatMap((h) => h.refs)));
  const isHidden = (b: Branch) => hiddenRefs.value.has(b.fullRef);

  function setHidden(refs: readonly string[]) {
    if (!path()) return Promise.resolve();
    repo.hiddenByRepo = { ...repo.hiddenByRepo, [path()]: [...refs] };
    return reload();
  }

  /** Leaves a branch out of the graph, with the one it follows. Names of branches that are gone are dropped. */
  function hide(b: Branch) {
    const known = new Set(all().map((x) => x.fullRef));
    return setHidden([...new Set([...repo.hidden.filter((r) => known.has(r)), ...refsOf(b, all())])]);
  }

  /** Shows hidden branches again, by the full names of their refs. */
  const show = (refs: readonly string[]) => setHidden(repo.hidden.filter((r) => !refs.includes(r)));
  const showBranch = (b: Branch) => show(refsOf(b, all()));
  const showAll = () => setHidden([]);

  // ── Only this branch ──

  const only = computed(() => repo.onlyThisBranch);

  function setOnly(on: boolean) {
    if (!path()) return Promise.resolve();
    repo.onlyByRepo = { ...repo.onlyByRepo, [path()]: on };
    return reload();
  }

  const marks = computed(() => (only.value ? history.marks : null));
  const unpushed = computed(() => new Set(marks.value?.unpushed ?? []));
  const isUnpushed = (hash: string) => unpushed.value.has(hash);
  const replaced = (hash: string) => marks.value?.replaced[hash] ?? null;

  // The marks follow the graph: any ref that moved is another graph. Old ones stay until the new are there.
  const token = newest();
  watch([() => repo.graph, only, path], async ([graph, on, at], [, , before]) => {
    const mine = token.begin();
    if (!on || !graph || at !== before) history.marks = null;
    if (!on || !graph || !at) return;
    try {
      const found = await askMarks(at);
      if (mine()) history.marks = found;
    } catch {
      if (mine()) history.marks = null;
    }
  });

  // ── Other worktrees ──

  const others = computed<WorktreeRow[]>(() =>
    worktrees.list.flatMap((w) =>
      !w.current && w.path !== path() && !w.missing && w.head && w.changes ? [{ path: w.path, name: w.name, branch: w.branch, head: w.head, changes: w.changes }] : [],
    ),
  );
  const othersNow = computed(() => JSON.stringify(others.value));
  /** The other worktrees the last request for the graph named. */
  let othersAsked = "";
  // The list may arrive while the graph loads: then the graph that arrives lacks their rows.
  watch([() => repo.graph, othersNow], ([graph, now]) => {
    if (graph && now !== othersAsked) void reload();
  });

  /** What a request for the graph says about all this. */
  function request(): GraphShows {
    othersAsked = othersNow.value;
    return { hidden: [...repo.hidden], only: only.value, worktrees: others.value };
  }

  return reactive({ hidden, isHidden, hide, show, showBranch, showAll, only, setOnly, isUnpushed, replaced, request });
}
