import { computed, reactive, ref, watch } from "vue";
import type { PrDraft } from "@/api";
import { api, errorText } from "@/api";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { useGithubStore } from "@/stores/github";
import { useNoticesStore } from "@/stores/notices";
import { useRepoStore } from "@/stores/repo";
import { useReposStore } from "@/stores/repos";
import { dialogContext } from "../shared/dialogContext";
import { newest } from "@/newest";

/** Create pull request: the base, a draft title and description from the commits, and opening it. */
function create(request: DialogRequest<"createPr">) {
  const dialogs = useDialogsStore();
  const github = useGithubStore();
  const repo = useRepoStore();
  const repoPath = useReposStore().current?.path ?? "";
  const branch = request.branch;
  const bases = github.prBases(branch);
  const forgeRepo = github.status?.repo;
  const repoName = forgeRepo ? `${forgeRepo.owner}/${forgeRepo.name}` : "";
  const close = () => dialogs.close(request);

  const base = ref(bases[0] ?? "main");
  const draft = ref<PrDraft | null>(null);
  const title = ref("");
  const body = ref("");
  const asDraft = ref(false);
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

  /** The branch has commits the remote does not: they are pushed first. */
  const needsPush = computed(() => !!draft.value && (draft.value.unpushed > 0 || !draft.value.onRemote));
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
      step.value = t("dialogs.createPr.opening", { ...github.words });
      const pr = await api.createPr(repoPath, branch, base.value, title.value, body.value, asDraft.value);
      close();
      useNoticesStore().say(t("operations.prOpened", { number: pr.number, title: pr.title, ...github.words }), { url: pr.url });
      await repo.refresh();
      await github.load();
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
