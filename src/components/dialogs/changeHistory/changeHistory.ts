import { computed, onMounted, reactive, ref, watch } from "vue";
import type { ChangeHistory, ChangeVersion, FileChange, ShownText } from "@/api";
import { errorText } from "@/format";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { useHistoryVM } from "@/viewmodels/history";
import { useRewriteVM } from "@/viewmodels/rewrite";
import { dialogContext } from "../shared/dialogContext";

/** What is shown of the chosen version. */
export type View = "since" | "now" | "patch";

/** Every version of one change, the chosen one compared, and bringing it back. */
function create(request: DialogRequest<"changeHistory">) {
  const dialogs = useDialogsStore();
  const vm = useHistoryVM().changes;
  const error = ref<string | null>(null);
  const fail = (e: unknown) => (error.value = errorText(e));

  const found = ref<ChangeHistory | null>(null);
  const chosen = ref<string | null>(null);
  const versions = computed(() => found.value?.versions ?? []);
  const version = computed(() => versions.value.find((v) => v.hash === chosen.value) ?? null);
  const here = computed(() => vm.versionHere(versions.value));
  const numberOf = (hash: string | null) => versions.value.find((v) => v.hash === hash)?.number ?? 1;

  /** Shows the change `hash` belongs to; also for a linked one, in the same dialog. */
  async function show(hash: string) {
    try {
      found.value = await vm.history(hash);
      chosen.value = hash;
      sideBySide.value = ends.value.length > 1;
      error.value = null;
    } catch (e) {
      fail(e);
    }
  }
  onMounted(() => show(request.hash));

  // ---- the chosen version ------------------------------------------------------------------------

  const views = computed<View[]>(() => {
    const v = version.value;
    if (!v || v.gone) return [];
    const from = versions.value.find((x) => x.hash === v.from);
    return [
      ...(from && !from.gone ? (["since"] as const) : []),
      ...(here.value && here.value.hash !== v.hash && here.value.hash !== v.from ? (["now"] as const) : []),
      "patch",
    ];
  });
  const view = ref<View>("since");
  const files = ref<FileChange[]>([]);
  const text = ref<ShownText | null>(null);

  watch(version, async (v) => {
    files.value = [];
    if (!v || v.gone) return;
    if (!views.value.includes(view.value)) view.value = views.value[0];
    try {
      const detail = await useHistoryVM().commitDetail(v.hash);
      if (version.value === v) files.value = detail.files;
    } catch (e) {
      fail(e);
    }
  });
  watch([version, view], async ([v, how]) => {
    text.value = null;
    if (!v || !views.value.includes(how)) return;
    try {
      const got = how === "patch" ? await vm.patch(v.hash) : await vm.difference(how === "since" ? v.from! : v.hash, how === "since" ? v.hash : here.value!.hash);
      if (version.value === v && view.value === how) text.value = got;
    } catch (e) {
      fail(e);
    }
  });

  // ---- versions that went different ways -----------------------------------------------------------

  const ends = computed(() => versions.value.filter((v) => v.diverged));
  const sideBySide = ref(false);
  const patches = ref<Record<string, ShownText>>({});
  watch(sideBySide, async (on) => {
    if (!on) return;
    try {
      const all = await Promise.all(ends.value.map(async (v) => [v.hash, await vm.patch(v.hash)] as const));
      patches.value = Object.fromEntries(all);
    } catch (e) {
      fail(e);
    }
  });

  // ---- bringing a version back: the dialog closes, so that the result is in view --------------------

  const blocked = computed(() => {
    if (useRewriteVM().busy || useRewriteVM().opBlocked) return t("menus.blocked");
    return here.value ? undefined : t("dialogs.changeHistory.nowhere");
  });
  const checking = ref(false);
  const close = () => dialogs.close(request);

  async function restore(v: ChangeVersion, file?: FileChange) {
    const now = here.value;
    if (!now || blocked.value || checking.value) return;
    // A renamed file: its old name comes back too, or goes.
    const wanted = file ? [file.path, ...(file.oldPath ? [file.oldPath] : [])] : [];
    checking.value = true;
    const outlook = await useRewriteVM()
      .checkRestoreVersion(now.hash, v.hash, wanted)
      .catch(fail)
      .finally(() => (checking.value = false));
    if (!outlook || typeof outlook === "string") return;
    if (outlook.refusal) {
      error.value = outlook.refusal;
      return;
    }
    const { branch, later, pushed } = outlook;
    const ok = await dialogs.confirm({
      title: t("dialogs.changeHistory.restoreTitle", { number: v.number }),
      message: [
        file
          ? t("dialogs.changeHistory.restoreFile", { file: file.path, number: v.number, branch })
          : t("dialogs.changeHistory.restoreAll", { number: v.number, branch }),
        ...(later ? [t("dialogs.changeHistory.later", later)] : []),
      ].join(" "),
      warning: pushed ? t("dialogs.changeHistory.pushed", pushed) : undefined,
      command: "git merge-tree + git commit-tree; git reset --keep",
      confirmLabel: t("dialogs.changeHistory.restore"),
      note: t("common.undoNote"),
    });
    if (!ok) return;
    close();
    await useRewriteVM().restoreVersion(now.hash, v.hash, wanted, pushed > 0);
  }

  function goTo(hash: string) {
    close();
    useHistoryVM().selectAndReveal(hash);
  }

  return reactive({
    found, error, versions, chosen, version, here, numberOf, show,
    views, view, files, text,
    ends, sideBySide, patches,
    blocked, checking, restore, close, goTo,
    requests: computed(() => vm.requestsOf(versions.value)),
  });
}

const context = dialogContext<ReturnType<typeof create>>("changeHistory");
export const provideChangeHistory = (request: DialogRequest<"changeHistory">) => context.provide(create(request));
export const useChangeHistory = () => context.use();
