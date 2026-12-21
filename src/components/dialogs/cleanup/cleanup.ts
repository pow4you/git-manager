import { computed, onMounted, reactive, ref } from "vue";
import type { Candidate, Outcome, Target } from "@/api";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { useUiStore } from "@/stores/ui";
import { dialogContext } from "../shared/dialogContext";
import { useAppVM } from "@/viewmodels/app";
import { useBranchesVM } from "@/viewmodels/branches";
import { describeDeletion, errorText } from "@/format";
import { useSyncVM } from "@/viewmodels/sync";
import { useRepositoriesVM } from "@/viewmodels/repositories";

/** What happened to one branch, and to restoring it. */
export type CleanupOutcome = Outcome & { restored?: string; restoreError?: string };

/** One branch, local or remote, as a stable key. */
export const targetKey = (x: Target) => `${x.kind}:${x.remote ?? ""}:${x.branch}`;
export const targetLabel = (x: Target) => (x.kind === "remote" ? `${x.remote}/${x.branch}` : x.branch);

/**
 * Clean up branches: merged and stale branches, local and remote, the ones picked, the commands
 * that delete them; afterwards what happened, with Restore.
 */
function create(request: DialogRequest<"cleanup">) {
  const dialogs = useDialogsStore();
  const repoPath = useRepositoriesVM().current?.path ?? "";
  const staleDays = useAppVM().staleDays;
  const close = () => dialogs.close(request);

  function openSettings() {
    close();
    useUiStore().openSettings("general");
  }

  const loading = ref(true);
  const busy = ref(false);
  const error = ref<string | null>(null);
  const candidates = ref<Candidate[]>([]);
  const mergedInto = ref<string | null>(null);
  const selected = ref(new Set<string>());
  const outcomes = ref<CleanupOutcome[] | null>(null);

  async function load() {
    loading.value = true;
    error.value = null;
    try {
      const result = await useBranchesVM().cleanupCandidates(repoPath, staleDays);
      candidates.value = result.candidates;
      mergedInto.value = result.mergedInto;
      selected.value = new Set(result.candidates.filter((c) => c.preselect).map((c) => targetKey(c.target)));
    } catch (e) {
      error.value = errorText(e);
    } finally {
      loading.value = false;
    }
  }
  onMounted(load);

  const local = computed(() => candidates.value.filter((c) => c.target.kind === "local"));
  const remote = computed(() => candidates.value.filter((c) => c.target.kind === "remote"));
  const chosen = computed(() => candidates.value.filter((c) => selected.value.has(targetKey(c.target))));
  const commands = computed(() => chosen.value.map((c) => describeDeletion(c.target)));
  const remoteCount = computed(() => chosen.value.filter((c) => c.target.kind === "remote").length);

  const isSelected = (c: Candidate) => selected.value.has(targetKey(c.target));

  function toggle(c: Candidate) {
    const k = targetKey(c.target);
    const next = new Set(selected.value);
    if (next.has(k)) next.delete(k);
    else next.add(k);
    selected.value = next;
  }

  function setAll(list: Candidate[], on: boolean) {
    const next = new Set(selected.value);
    for (const c of list) {
      if (on) next.add(targetKey(c.target));
      else next.delete(targetKey(c.target));
    }
    selected.value = next;
  }

  async function run() {
    busy.value = true;
    error.value = null;
    try {
      outcomes.value = await useBranchesVM().deleteTargets(
        repoPath,
        chosen.value.map((c) => c.target),
      );
      // The dialog stays open, and the branches behind it are up to date too.
      void useSyncVM().settled();
    } catch (e) {
      error.value = errorText(e);
    } finally {
      busy.value = false;
    }
  }

  async function restore(o: CleanupOutcome) {
    busy.value = true;
    try {
      o.restored = await useBranchesVM().restore(repoPath, o.target);
      o.restoreError = undefined;
      // The dialog stays open, and the branches behind it are up to date too.
      void useSyncVM().settled();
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
    candidates,
    mergedInto,
    outcomes,
    local,
    remote,
    chosen,
    commands,
    remoteCount,
    isSelected,
    toggle,
    setAll,
    run,
    restore,
    openSettings,
    close,
  });
}

const context = dialogContext<ReturnType<typeof create>>("cleanup");
export const provideCleanup = (request: DialogRequest<"cleanup">) => context.provide(create(request));
export const useCleanup = context.use;
