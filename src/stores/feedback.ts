import { defineStore } from "pinia";
import { ref } from "vue";
import type { Crash } from "@/api";
import { api } from "@/api";
import type { RecentError, ReportKind } from "@/feedback";
import { t } from "@/i18n";
import { useDialogsStore } from "./dialogs";
import { useNoticesStore } from "./notices";
import { useSettingsStore } from "./settings";

/** How many errors of this session a report can include. */
const KEEP_ERRORS = 20;

/**
 * Errors and crashes a report can include. Nothing here sends anything: with the `offerReports`
 * setting on, a crash from the last run and an uncaught error offer the feedback dialog, where
 * the user sees the report before it goes out.
 */
export const useFeedbackStore = defineStore("feedback", () => {
  /** This session's errors, oldest first. */
  const errors = ref<RecentError[]>([]);
  /** Crashes of earlier runs, taken from disk at start. */
  const crashes = ref<Crash[]>([]);
  /** Messages already offered for a report this session, so one error asks once. */
  const offered = new Set<string>();

  function open(kind: ReportKind = "bug") {
    useDialogsStore().open("feedback", { report: kind });
  }

  /** Remember an error; an uncaught one also offers a report (once per message). */
  function recordError(message: string, source: RecentError["source"]) {
    errors.value = [...errors.value, { at: Date.now(), message, source }].slice(-KEEP_ERRORS);
    if (source !== "uncaught" || !useSettingsStore().values.offerReports || offered.has(message)) return;
    offered.add(message);
    useNoticesStore().say(t("dialogs.feedback.offerError"), {
      action: { label: t("dialogs.feedback.offerAction"), run: () => open("bug") },
    });
  }

  /** At start, after the settings: take the crash files and offer to report them. */
  async function checkCrashes() {
    try {
      crashes.value = await api.takeCrashReports();
    } catch {
      return;
    }
    if (!crashes.value.length || !useSettingsStore().values.offerReports) return;
    useNoticesStore().say(t("dialogs.feedback.offerCrash", crashes.value.length), {
      action: { label: t("dialogs.feedback.offerAction"), run: () => open("crash") },
    });
  }

  return { errors, crashes, open, recordError, checkCrashes };
});
