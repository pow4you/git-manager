import { computed, onMounted, reactive, ref, watch } from "vue";
import { errorText } from "@/format";
import type { Archived, Lost, Then, Timeline } from "@/gateway/undo";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import type { Comeback } from "@/timeline";
import { backLines, byDay, comebacks } from "@/timeline";
import { useRewriteVM } from "@/viewmodels/rewrite";
import { useUndoVM } from "@/viewmodels/undo";
import { dialogContext } from "../shared/dialogContext";

/** The timeline: every moment, the chosen one against now, and the list of what can come back. */
function create(request: DialogRequest<"timeline">) {
  const dialogs = useDialogsStore();
  const vm = useUndoVM().timeline;
  const tab = ref<"moments" | "back">(request.tab ?? "moments");
  const error = ref<string | null>(null);
  const fail = (e: unknown) => (error.value = errorText(e));

  // ---- moments ---------------------------------------------------------------------------------

  const timeline = ref<Timeline | null>(null);
  const chosen = ref<string | null>(null);
  const then = ref<Then | null>(null);
  const days = computed(() => byDay(timeline.value?.points ?? []));
  const point = computed(() => timeline.value?.points.find((p) => p.id === chosen.value) ?? null);

  async function load() {
    timeline.value = await vm.list();
    if (!point.value) chosen.value = timeline.value.points[0]?.id ?? null;
  }
  onMounted(() => load().catch(fail));

  watch(chosen, async (id) => {
    then.value = null;
    if (!id) return;
    try {
      const found = await vm.at(id);
      if (chosen.value !== id) return;
      then.value = found;
      error.value = null;
    } catch (e) {
      if (chosen.value === id) fail(e);
    }
  });

  async function setUntracked(on: boolean) {
    try {
      await vm.setUntracked(on);
      await load();
    } catch (e) {
      fail(e);
    }
  }

  // ---- what can come back ----------------------------------------------------------------------

  const archived = ref<Archived[]>([]);
  const lost = ref<Lost[]>([]);
  /** Older versions of commits that are still on a branch show too. */
  const replaced = ref(false);
  const searching = ref(false);
  let asked = false;
  const list = computed(() => comebacks(archived.value, lost.value, replaced.value));
  const hidden = computed(() => lost.value.filter((l) => l.replaced).length);

  /** What is known at once first, then what git has to look for. */
  async function search() {
    if (asked) return;
    asked = true;
    searching.value = true;
    try {
      [archived.value, lost.value] = await Promise.all([vm.archived(), vm.lost(false)]);
      lost.value = await vm.lost(true);
    } catch (e) {
      fail(e);
    } finally {
      searching.value = false;
    }
  }
  watch(tab, (now) => now === "back" && void search(), { immediate: true });

  // ---- bringing back: the dialog closes, so that the result is in view -----------------------------

  /** Why nothing can be changed now, if so. */
  const blocked = computed(() => (useRewriteVM().busy || useRewriteVM().opBlocked ? t("menus.blocked") : undefined));
  const close = () => dialogs.close(request);

  async function restoreAll() {
    const at = then.value;
    if (!at) return;
    const ok = await dialogs.confirm({
      title: t("dialogs.timeline.allTitle"),
      message: t(at.files.length ? "dialogs.timeline.allMessageWork" : "dialogs.timeline.allMessage", {
        place: at.head.branch ?? t("dialogs.timeline.detached"),
      }),
      lines: [...backLines(at.branches), ...(at.tags ? [t("dialogs.timeline.back.tags", at.tags)] : [])],
      note: t("dialogs.timeline.allNote"),
      confirmLabel: t("dialogs.timeline.all"),
    });
    if (!ok) return;
    close();
    await vm.restoreAll(at.id);
  }

  function restoreBranch(name: string) {
    const id = then.value?.id;
    if (!id) return;
    close();
    void vm.restoreBranch(id, name);
  }

  function restoreWork() {
    const id = then.value?.id;
    if (!id) return;
    close();
    void vm.restoreWork(id);
  }

  function bringBack(c: Comeback) {
    close();
    void vm.bringBack(c);
  }

  return reactive({
    tab, error, timeline, chosen, then, days, point, setUntracked,
    list, replaced, hidden, searching,
    blocked, close, restoreAll, restoreBranch, restoreWork, bringBack,
  });
}

const context = dialogContext<ReturnType<typeof create>>("timeline");
export const provideTimeline = (request: DialogRequest<"timeline">) => context.provide(create(request));
export const useTimeline = () => context.use();
