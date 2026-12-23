import { computed, onMounted, reactive, ref, watch } from "vue";
import type { AbsorbAllow, AbsorbCheck, AbsorbPlan, AbsorbStop, AbsorbTarget, Block } from "@/api";
import { errorText } from "@/format";
import { t } from "@/i18n";
import { newest } from "@/newest";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { useChangesVM } from "@/viewmodels/changes";
import { useRepositoriesVM } from "@/viewmodels/repositories";
import { useRewriteVM } from "@/viewmodels/rewrite";
import { dialogContext, dialogTask } from "../shared/dialogContext";

/** The place of blocks that stay staged. */
export const STAGED = "staged";

/** What stops the walk, with the option that goes past it. */
const OPTION: Record<AbsorbStop, keyof AbsorbAllow> = { pushed: "pushed", merge: "merges", author: "authors" };

/**
 * Absorb: the commits of the branch, newest first, with the staged blocks that would go into each,
 * and the ones that stay staged. Blocks move by dragging or by "Move to"; what that would do is
 * checked in memory after every change.
 */
function create(request: DialogRequest<"absorb">) {
  const repoPath = useRepositoriesVM().current?.path ?? "";
  const changes = useChangesVM();
  const close = () => useDialogsStore().close(request);

  const plan = ref<AbsorbPlan | null>(null);
  const loading = ref(true);
  const { busy, error, run } = dialogTask();
  const allow = reactive<AbsorbAllow>({ pushed: false, merges: false, authors: false });
  /** Where the user put blocks: a commit's hash or `STAGED`, by block id. */
  const moved = ref(new Map<string, string>());

  const loads = newest();
  async function load() {
    const mine = loads.begin();
    loading.value = true;
    error.value = null;
    try {
      const found = await changes.absorb.load(repoPath, { ...allow });
      if (!mine()) return;
      if (!found) return close();
      plan.value = found;
    } catch (e) {
      if (mine()) error.value = errorText(e);
    } finally {
      if (mine()) loading.value = false;
    }
  }
  onMounted(load);
  watch(allow, load);

  /** The options on offer: the one the walk stopped for, and the ones in use. */
  const options = computed(() =>
    (Object.keys(OPTION) as AbsorbStop[]).filter((s) => allow[OPTION[s]] || plan.value?.stopped?.why === s).map((s) => OPTION[s]),
  );

  const commits = computed<AbsorbTarget[]>(() => plan.value?.commits ?? []);
  /** The commits that can take blocks. */
  const targets = computed(() => commits.value.filter((c) => !c.merge));

  /** Where each block is, by place. */
  const placed = computed(() => {
    const out = new Map<string, Block[]>();
    const known = new Set(targets.value.map((c) => c.hash));
    plan.value?.units.forEach((u, i) => {
      const wanted = moved.value.get(u.id);
      const at = wanted === STAGED || (wanted && known.has(wanted)) ? wanted : (plan.value?.targets[i] ?? STAGED);
      out.set(at, [...(out.get(at) ?? []), u]);
    });
    return out;
  });
  const unitsAt = (place: string) => placed.value.get(place) ?? [];

  function move(unit: string, place: string) {
    const i = plan.value?.units.findIndex((u) => u.id === unit) ?? -1;
    if (i < 0) return;
    const next = new Map(moved.value);
    // Back where the plan had it, its reason holds again.
    if ((plan.value?.targets[i] ?? STAGED) === place) next.delete(unit);
    else next.set(unit, place);
    moved.value = next;
  }
  const reasonOf = (u: Block) => (moved.value.has(u.id) ? t("dialogs.absorb.byYou") : u.reason);

  const groups = computed(() =>
    targets.value.map((c) => ({ commit: c.hash, units: unitsAt(c.hash).map((u) => u.id) })).filter((g) => g.units.length),
  );
  const count = computed(() => groups.value.reduce((n, g) => n + g.units.length, 0));

  // What it would do, checked shortly after every change.
  const check = ref<AbsorbCheck | null>(null);
  const checking = ref(false);
  let timer: ReturnType<typeof setTimeout> | undefined;
  const token = newest();
  watch(groups, () => {
    clearTimeout(timer);
    const mine = token.begin();
    check.value = null;
    checking.value = !!groups.value.length;
    if (!plan.value || !groups.value.length) return;
    const { head } = plan.value;
    timer = setTimeout(async () => {
      try {
        const found = await changes.absorb.check(repoPath, head, groups.value, { ...allow });
        if (!mine()) return;
        check.value = found;
        error.value = null;
      } catch (e) {
        if (mine()) error.value = errorText(e);
      } finally {
        if (mine()) checking.value = false;
      }
    }, 250);
  });

  const canApply = computed(() => !!check.value && !check.value.conflict && !busy.value && !loading.value);

  async function apply() {
    if (!plan.value || !canApply.value) return;
    const { head } = plan.value;
    let message = "";
    const ok = await run(async () => {
      message = await changes.absorb.apply(repoPath, head, groups.value, { ...allow });
    });
    if (!ok) return;
    close();
    void useRewriteVM().resplitted(message);
  }

  return reactive({
    plan, loading, busy, error, allow, options, commits, targets, unitsAt, move, reasonOf, count, check, checking, canApply, apply, close,
  });
}

const context = dialogContext<ReturnType<typeof create>>("absorb");
export const provideAbsorb = (request: DialogRequest<"absorb">) => context.provide(create(request));
export const useAbsorb = context.use;
