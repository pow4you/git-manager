// View-model: the work the user waits for and how far along it is, for the card at the window's bottom or
// in the dialog that started it. Whoever starts something that may take long wraps it in `during`;
// the backend's `work-progress` events move it along.
import { defineStore } from "pinia";
import { computed } from "vue";
import { workEvents } from "@/gateway/work";
import type { WorkTold } from "@/gateway/work";
import { t } from "@/i18n";
import type { PartName, Progress, Section, WorkKind } from "@/progress";
import { startProgress, STOPPED } from "@/progress";
import { useWorkStore } from "@/stores/work";

/** How long a bar stays once it is over: the bubbles fly, or it is seen and heard that it failed. */
const STAYS = { done: 666, failed: 1333, stopped: 333 };

export const useWorkVM = defineStore("workVM", () => {
  const work = useWorkStore();

  function begin(kind: WorkKind): Progress {
    const p = startProgress(kind);
    work.now = p;
    return work.now!;
  }

  function leave(p: Progress) {
    const gone = () => {
      if (work.now === p) work.now = null;
    };
    if (p.shown && p.over) setTimeout(gone, STAYS[p.over]);
    else gone();
  }
  function end(p: Progress) {
    p.finish();
    leave(p);
  }
  function fail(p: Progress) {
    p.fail();
    leave(p);
  }

  function stop(p: Progress) {
    p.stop();
    leave(p);
  }

  /** Runs `action` with a bar, if it takes long enough for one; begun already, or one of this kind. */
  async function during<T>(what: WorkKind | Progress, action: (p: Progress) => Promise<T>): Promise<T> {
    const p = typeof what === "string" ? begin(what) : what;
    try {
      const result = await action(p);
      end(p);
      return result;
    } catch (e) {
      if (String(e) === STOPPED) stop(p);
      else fail(p);
      throw e;
    }
  }

  function hear(told: WorkTold) {
    const p = work.now;
    if (!p) return;
    if (told.type === "part") p.part(told.part, told.percent);
    else if (told.type === "steps") p.steps(told.steps);
    else p.step(told.done, told.of);
  }

  /** Follows the backend; returns the function that stops listening. */
  async function listenForWork(): Promise<() => void> {
    try {
      return await workEvents.progress(hear);
    } catch {
      return () => {}; // Not running in Tauri.
    }
  }

  // ---- in words ------------------------------------------------------------------------------

  function nameOf(p: Progress, s: Section): string {
    if (s.name) return s.name;
    if (s.part === "work") return t(`progress.kinds.${p.kind}`);
    if (s.part) return t(`progress.parts.${s.part as PartName}`);
    const of = p.sections[p.sections.length - 1].to;
    return s.from === s.to ? t("progress.step", { n: s.from, of }) : t("progress.stepRange", { from: s.from, to: s.to, of });
  }
  /** A section's name, with how much of it is done when that is known. */
  function sectionText(p: Progress, s: Section): string {
    const name = nameOf(p, s);
    if (s.state === "now" && s.percent !== null) return t("progress.percent", { name, percent: s.percent });
    if (s.state === "skipped" || s.state === "failed") return t(`progress.${s.state}`, { name });
    return name;
  }
  /** Where the work is: "Pulling: Receiving 45 %". */
  function textOf(p: Progress): string {
    const what = t(`progress.kinds.${p.kind}`);
    if (p.over === "done") return t("progress.done", { what });
    const s = p.sections.find((x) => x.state === "now" || x.state === "failed");
    return !s || s.part === "work" ? what : t("progress.at", { what, where: sectionText(p, s) });
  }

  return {
    now: computed(() => work.now),
    inDialog: computed({ get: () => work.inDialog, set: (on) => (work.inDialog = on) }),
    begin,
    end,
    fail,
    during,
    listenForWork,
    sectionText,
    textOf,
  };
});
