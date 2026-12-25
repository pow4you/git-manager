import { computed, onMounted, reactive, ref } from "vue";
import type { Candidate, Outcome, Target } from "@/api";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { useUiStore } from "@/stores/ui";
import { dialogContext, dialogTask } from "../shared/dialogContext";
import { useAppVM } from "@/viewmodels/app";
import { useBranchesVM } from "@/viewmodels/branches";
import { describeDeletion, errorText, relativeTime } from "@/format";
import { t } from "@/i18n";
import { useSyncVM } from "@/viewmodels/sync";
import { useRepositoriesVM } from "@/viewmodels/repositories";
import { useWorktreesVM } from "@/viewmodels/worktrees";
import { useWorkVM } from "@/viewmodels/work";

export type GroupId = "local" | "remote" | "stale" | "worktrees" | "stashes" | "storage";

/** One thing that can go. */
interface Item {
  key: string;
  name: string;
  /** Small and gray after the name. */
  detail: string;
  target?: Target;
}
export interface Group {
  id: GroupId;
  items: Item[];
  /** All or nothing: git does it in one go. */
  whole: boolean;
}
/** What happened to one of them, and to restoring it. */
export interface CleanupOutcome {
  key: string;
  name: string;
  ok: boolean;
  message: string;
  target?: Target;
  restored?: string;
  restoreError?: string;
}

/** One branch, local or remote, as a stable key. */
const targetKey = (x: Target) => `${x.kind}:${x.remote ?? ""}:${x.branch}`;
const targetLabel = (x: Target) => (x.kind === "remote" ? `${x.remote}/${x.branch}` : x.branch);

/**
 * Clean: everything the repository no longer needs, in groups: finished and old branches, worktrees
 * whose folder is gone, old stashes, loose files in git's storage. The ones picked, the commands
 * that remove them; afterwards what happened, with Restore for branches.
 */
function create(request: DialogRequest<"cleanup">) {
  const dialogs = useDialogsStore();
  const branches = useBranchesVM();
  const sync = useSyncVM();
  const worktrees = useWorktreesVM();
  const repos = useRepositoriesVM();
  const repoPath = repos.current?.path ?? "";
  const staleDays = useAppVM().staleDays;
  const close = () => dialogs.close(request);

  function openSettings() {
    close();
    useUiStore().openSettings("general");
  }

  const { busy, error, run: task } = dialogTask();
  const loading = ref(true);
  const candidates = ref<Candidate[]>([]);
  const mergedInto = ref<string | null>(null);
  /** Git's storage has many loose files. */
  const untidy = ref(false);
  const selected = ref(new Set<string>());
  const outcomes = ref<CleanupOutcome[] | null>(null);

  const oldStashes = sync.stashes.filter((s) => s.time < Date.now() / 1000 - staleDays * 86_400);
  const lost = worktrees.list.filter((w) => w.missing);

  onMounted(async () => {
    try {
      const found = await branches.cleanupCandidates(repoPath, staleDays);
      candidates.value = found.candidates;
      mergedInto.value = found.mergedInto;
      // Old branches and stashes may still matter to someone: those are for the user to pick.
      const sure = found.candidates.filter((c) => c.preselect).map((c) => targetKey(c.target));
      selected.value = new Set([...selected.value, ...sure, ...lost.map((w) => w.path)]);
    } catch (e) {
      error.value = errorText(e);
    } finally {
      loading.value = false;
    }
  });
  // Measuring the storage may take longer; its line joins the others.
  onMounted(async () => {
    untidy.value = await repos.health().then((h) => h.untidy, () => false);
    if (untidy.value) selected.value = new Set([...selected.value, "storage"]);
  });

  const branchItems = (list: Candidate[]): Item[] =>
    list.map((c) => {
      const when = relativeTime(c.lastCommit);
      const into = c.mergedParent ? `${t("dialogs.cleanup.into", { branch: c.mergedParent })} · ` : "";
      return { key: targetKey(c.target), name: targetLabel(c.target), detail: into + when, target: c.target };
    });
  const merged = (kind: Target["kind"]) => candidates.value.filter((c) => c.reason === "merged" && c.target.kind === kind);

  const groups = computed<Group[]>(() => {
    const all: Group[] = [
      { id: "local", whole: false, items: branchItems(merged("local")) },
      { id: "remote", whole: false, items: branchItems(merged("remote")) },
      { id: "stale", whole: false, items: branchItems(candidates.value.filter((c) => c.reason === "stale")) },
      { id: "worktrees", whole: true, items: lost.map((w) => ({ key: w.path, name: w.name, detail: w.path })) },
      { id: "stashes", whole: false, items: oldStashes.map((s) => ({ key: s.hash, name: s.message, detail: relativeTime(s.time) })) },
      { id: "storage", whole: true, items: untidy.value ? [{ key: "storage", name: "", detail: "" }] : [] },
    ];
    return all.filter((g) => g.items.length);
  });

  const isSelected = (key: string) => selected.value.has(key);
  const picked = (g: Group) => g.items.filter((i) => isSelected(i.key));
  const pickedIn = (id: GroupId) => groups.value.filter((g) => g.id === id).flatMap(picked);
  const chosen = computed(() => groups.value.flatMap(picked));

  function set(keys: string[], on: boolean) {
    const next = new Set(selected.value);
    for (const key of keys) {
      if (on) next.add(key);
      else next.delete(key);
    }
    selected.value = next;
  }
  const toggle = (key: string) => set([key], !isSelected(key));
  /** All of a group, or none when all are picked. */
  const toggleGroup = (g: Group) => set(g.items.map((i) => i.key), picked(g).length < g.items.length);

  const targets = computed(() => chosen.value.flatMap((i) => (i.target ? [i.target] : [])));
  const remoteCount = computed(() => targets.value.filter((x) => x.kind === "remote").length);
  const stashes = computed(() => oldStashes.filter((s) => isSelected(s.hash)));
  const commands = computed(() => [
    ...(pickedIn("worktrees").length ? ["git worktree prune"] : []),
    ...targets.value.map(describeDeletion),
    ...stashes.value.map((s) => `git stash drop ${s.name}`),
    ...(isSelected("storage") ? ["git maintenance run"] : []),
  ]);

  /** Each kind on its own, so that one that fails does not keep the others from being cleaned. */
  async function clean(): Promise<CleanupOutcome[]> {
    const out: CleanupOutcome[] = [];
    const attempt = async (names: Pick<Item, "key" | "name">[], action: () => Promise<string>) => {
      const [ok, message] = await action().then(
        (said) => [true, said] as const,
        (e) => [false, errorText(e)] as const,
      );
      out.push(...names.map((i) => ({ key: i.key, name: i.name, ok, message })));
    };
    type Job = { group: GroupId; size: number; run: () => Promise<unknown> };
    const all: Job[] = [
      // First: a branch checked out in a lost worktree cannot be deleted before.
      { group: "worktrees", size: pickedIn("worktrees").length, run: () => attempt(pickedIn("worktrees"), worktrees.prune) },
      {
        group: "local",
        size: targets.value.length,
        run: async () => {
          const names = targets.value.map((x) => ({ key: targetKey(x), name: targetLabel(x) }));
          try {
            const done: Outcome[] = await branches.deleteTargets(repoPath, targets.value);
            out.push(...done.map((o) => ({ ...o, key: targetKey(o.target), name: targetLabel(o.target) })));
          } catch (e) {
            out.push(...names.map((n) => ({ ...n, ok: false, message: errorText(e) })));
          }
        },
      },
      {
        group: "stashes",
        size: stashes.value.length,
        run: async () => {
          for (const s of stashes.value)
            await attempt([{ key: s.hash, name: s.message }], () => sync.dropStashNow(s).then(() => t("dialogs.cleanup.dropped")));
        },
      },
      {
        group: "storage",
        size: isSelected("storage") ? 3 : 0,
        run: () => attempt([{ key: "storage", name: t("dialogs.cleanup.group.storage.title") }], () => repos.maintain().then(() => t("dialogs.cleanup.packed"))),
      },
    ];
    const jobs = all.filter((j) => j.size);
    await useWorkVM().during("clean", async (bar) => {
      bar.steps(jobs.map((j) => ({ name: t(`dialogs.cleanup.group.${j.group}.title`), size: j.size })));
      for (const [i, job] of jobs.entries()) {
        await job.run();
        bar.step(i + 1, jobs.length);
      }
    });
    return out;
  }

  const run = () =>
    task(async () => {
      outcomes.value = await clean();
      // The dialog stays open, and what is behind it is up to date too.
      void sync.settled();
    });

  async function restore(o: CleanupOutcome) {
    if (!o.target) return;
    busy.value = true;
    try {
      o.restored = await branches.restore(repoPath, o.target);
      o.restoreError = undefined;
      void sync.settled();
    } catch (e) {
      o.restoreError = errorText(e);
    } finally {
      busy.value = false;
    }
  }

  return reactive({
    staleDays,
    loading,
    busy,
    error,
    mergedInto,
    groups,
    outcomes,
    chosen,
    commands,
    remoteCount,
    isSelected,
    picked,
    toggle,
    toggleGroup,
    run,
    restore,
    openSettings,
    close,
  });
}

const context = dialogContext<ReturnType<typeof create>>("cleanup");
export const provideCleanup = (request: DialogRequest<"cleanup">) => context.provide(create(request));
export const useCleanup = context.use;
