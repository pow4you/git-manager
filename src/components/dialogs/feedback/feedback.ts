import { computed, reactive, ref, watch } from "vue";
import { errorText } from "@/format";
import type { ReportContext } from "@/gateway/app";
import type { ReportKind } from "@/feedback";
import { BODY_MAX, issueUrl, reportBody, reportTitle } from "@/feedback";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { useNoticesStore } from "@/stores/notices";
import { dialogContext, dialogTask } from "../shared/dialogContext";
import { typedText } from "../shared/typedText";
import { newest } from "@/newest";
import { useAccountsVM } from "@/viewmodels/accounts";
import { useAppVM } from "@/viewmodels/app";
import { formCheck } from "../shared/formCheck";

/** How many log lines "Include the log" adds. */
export const LOG_LINES = 100;

/**
 * Feedback: a bug, an idea or a crash, with what the user ticks attached (versions, this
 * session's errors, crashes of earlier runs, the end of the log), filed as a GitHub issue with
 * one of the user's github.com accounts, or opened prefilled in the browser.
 */
function create(request: DialogRequest<"feedback">) {
  const dialogs = useDialogsStore();
  const feedback = useAppVM().feedback;
  const notices = useNoticesStore();
  const { busy, error, run } = dialogTask();

  const kind = ref<ReportKind>(request.report ?? "bug");
  /** A report about a crash starts with what the crash said. */
  const suggested = kind.value === "crash" ? (feedback.crashes[feedback.crashes.length - 1]?.message.split("\n")[0].slice(0, 80) ?? "") : "";
  const kept = typedText<{ kind: ReportKind; title: string; description: string }>("feedback", kind.value === "crash" ? "crash" : null);
  if (kept.saved && !request.report && (kept.saved.kind !== "crash" || feedback.crashes.length)) kind.value = kept.saved.kind;
  const title = ref(kept.saved?.title ?? suggested);
  const description = ref(kept.saved?.description ?? "");
  kept.follow(() =>
    (title.value && title.value !== suggested) || description.value ? { kind: kind.value, title: title.value, description: description.value } : null,
  );
  function startOver() {
    kept.restored.value = false;
    title.value = suggested;
    description.value = "";
  }

  const includeSystem = ref(true);
  const includeErrors = ref(kind.value !== "idea" && feedback.errors.length > 0);
  const includeCrashes = ref(kind.value === "crash" && feedback.crashes.length > 0);
  const includeLog = ref(false);
  // Ideas rarely need errors; switching kind follows that until a box is ticked by hand.
  watch(kind, (k) => {
    if (k === "idea") includeErrors.value = false;
    if (k === "crash") includeCrashes.value = feedback.crashes.length > 0;
  });

  const context = ref<ReportContext | null>(null);
  const token = newest();
  watch(
    includeLog,
    async (log) => {
      const mine = token.begin();
      try {
        const c = await feedback.context(log ? LOG_LINES : 0);
        if (mine()) context.value = c;
      } catch (e) {
        if (mine()) error.value = errorText(e);
      }
    },
    { immediate: true },
  );

  /** github.com logins from the profiles; reports go out as one of them. */
  const accounts = ref<string[]>([]);
  /** A login, or "" for the browser. */
  const sendAs = ref("");
  void useAccountsVM()
    .listProfiles()
    .then((list) => {
      accounts.value = [...new Set(list.filter((p) => p.login && (p.host || "github.com") === "github.com").map((p) => p.login))];
      if (accounts.value.length && !sendAs.value) sendAs.value = accounts.value[0];
    })
    .catch(() => undefined);

  const body = computed(() =>
    reportBody({
      kind: kind.value,
      description: description.value,
      context: includeSystem.value ? context.value : null,
      errors: includeErrors.value ? feedback.errors : [],
      crashes: includeCrashes.value ? feedback.crashes : [],
      log: includeLog.value ? context.value?.log : "",
    }),
  );
  const fullTitle = computed(() => reportTitle(kind.value, title.value));
  const tooLong = computed(() => body.value.length > BODY_MAX);
  /** The log is still being read. */
  const blocked = computed(() => includeLog.value && !context.value?.log && !error.value);
  const form = formCheck((asked) => ({
    title: asked && !title.value.trim() && t("common.needed"),
    description: tooLong.value && t("dialogs.feedback.tooLong"),
  }));

  const close = () => dialogs.close(request);
  async function submit() {
    if (busy.value || blocked.value || !form.passes()) return;
    await run(async () => {
      if (sendAs.value) {
        const sent = await feedback.send(sendAs.value, fullTitle.value, body.value);
        kept.used();
        close();
        notices.say(t("dialogs.feedback.sent", { number: sent.number }), { url: sent.url });
        return;
      }
      const { url, fits } = issueUrl(fullTitle.value, body.value, t("dialogs.feedback.pasteHere"));
      if (!fits) await navigator.clipboard.writeText(body.value);
      await feedback.openIssuePage(url);
      kept.used();
      close();
      notices.say(t(fits ? "dialogs.feedback.openedBrowser" : "dialogs.feedback.copiedBrowser"));
    });
  }

  return reactive({
    busy,
    error,
    kind,
    title,
    description,
    restored: kept.restored,
    startOver,
    includeSystem,
    includeErrors,
    includeCrashes,
    includeLog,
    errorCount: computed(() => feedback.errors.length),
    crashCount: computed(() => feedback.crashes.length),
    accounts,
    sendAs,
    body,
    fullTitle,
    wrong: form.wrong,
    blocked,
    close,
    submit,
  });
}

const context = dialogContext<ReturnType<typeof create>>("feedback");
export const provideFeedback = (request: DialogRequest<"feedback">) => context.provide(create(request));
export const useFeedback = context.use;
