import { computed, reactive, ref, watch } from "vue";
import type { PrDraft } from "@/api";
import { api, errorText } from "@/api";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { useForgeStore } from "@/stores/forge";
import { useNoticesStore } from "@/stores/notices";
import { useRepoStore } from "@/stores/repo";
import { useReposStore } from "@/stores/repos";
import { dialogContext } from "../shared/dialogContext";
import { newest } from "@/newest";

/** Create pull request: the base, a draft title and description from the commits, pushing the
 * branch first (asked when the remote has it but is behind), and opening it. */
function create(request: DialogRequest<"createPr">) {
  const dialogs = useDialogsStore();
  const forge = useForgeStore();
  const repo = useRepoStore();
  const repoPath = useReposStore().current?.path ?? "";
  const branch = request.branch;
  const bases = forge.prBases(branch);
  const forgeRepo = forge.status?.repo;
  const repoName = forgeRepo ? `${forgeRepo.owner}/${forgeRepo.name}` : "";
  const close = () => dialogs.close(request);

  const base = ref(bases[0] ?? "main");
  const draft = ref<PrDraft | null>(null);
  const title = ref("");
  const body = ref("");
  const asDraft = ref(false);
  /** Push the commits the remote lacks first; asked when the branch is there but behind. */
  const push = ref(true);
  /** The title or description was edited: a new base keeps them. */
  const touched = ref(false);
  const loading = ref(false);
  const busy = ref(false);
  /** What runs now, in the footer. */
  const step = ref("");
  const error = ref<string | null>(null);

  const token = newest();
  watch(
    base,
    async (b) => {
      const mine = token.begin();
      loading.value = true;
      error.value = null;
      try {
        const d = await api.prDraft(repoPath, branch, b);
        if (!mine()) return;
        draft.value = d;
        if (!touched.value) {
          title.value = d.title;
          body.value = d.body;
        }
      } catch (e) {
        if (mine()) error.value = errorText(e);
      } finally {
        if (mine()) loading.value = false;
      }
    },
    { immediate: true },
  );

  /** The remote has the branch but not all of it: whether to push first is up to the user. */
  const canSkipPush = computed(() => !!draft.value && draft.value.onRemote && draft.value.unpushed > 0);
  /** Pushed before the request opens: always when the remote lacks the branch (the forge needs
   * it), else when asked. */
  const needsPush = computed(() => !!draft.value && (!draft.value.onRemote || (canSkipPush.value && push.value)));
  const canCreate = computed(
    () => !busy.value && !loading.value && !!draft.value && draft.value.commits > 0 && !!title.value.trim(),
  );

  async function submit() {
    if (!draft.value) return;
    busy.value = true;
    error.value = null;
    try {
      if (needsPush.value) {
        step.value = t("dialogs.createPr.pushing", { branch });
        await api.pushBranch(repoPath, branch);
        void repo.refresh();
      }
      step.value = t("dialogs.createPr.opening", { ...forge.words });
      const pr = await api.createPr(repoPath, branch, base.value, title.value, body.value, asDraft.value);
      close();
      useNoticesStore().say(t("operations.prOpened", { number: pr.number, title: pr.title, ...forge.words }), { url: pr.url });
      await repo.refresh();
      await forge.load();
    } catch (e) {
      error.value = errorText(e);
    } finally {
      busy.value = false;
      step.value = "";
    }
  }

  return reactive({
    branch,
    bases,
    repoName,
    base,
    draft,
    title,
    body,
    asDraft,
    push,
    canSkipPush,
    touched,
    loading,
    busy,
    step,
    error,
    needsPush,
    canCreate,
    close,
    submit,
  });
}

const context = dialogContext<ReturnType<typeof create>>("createPr");
export const provideCreatePr = (request: DialogRequest<"createPr">) => context.provide(create(request));
export const useCreatePr = context.use;
