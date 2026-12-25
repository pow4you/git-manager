import { computed, reactive, ref, watch } from "vue";
import type { PrDraft } from "@/gateway/forge";
import { errorText } from "@/format";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { useForgeVM } from "@/viewmodels/forge";
import { useRepositoriesVM } from "@/viewmodels/repositories";
import { dialogContext } from "../shared/dialogContext";
import { useOutgoing } from "../shared/outgoing";
import { typedText } from "../shared/typedText";
import { newest } from "@/newest";
import { formCheck } from "../shared/formCheck";

/** Create pull request: the base, a draft title and description from the commits, pushing the
 * branch first (asked when the remote has it but is behind), and opening it. */
function create(request: DialogRequest<"createPr">) {
  const dialogs = useDialogsStore();
  const forge = useForgeVM();
  const branch = request.branch;
  const bases = forge.prBases(branch);
  const forgeRepo = forge.status?.repo;
  const repoName = forgeRepo ? `${forgeRepo.owner}/${forgeRepo.name}` : "";
  const close = () => dialogs.close(request);

  const base = ref(bases[0] ?? "main");
  const draft = ref<PrDraft | null>(null);
  const kept = typedText<{ title: string; body: string }>("createPr", useRepositoriesVM().current?.path ?? "", branch);
  const title = ref(kept.saved?.title ?? "");
  const body = ref(kept.saved?.body ?? "");
  const asDraft = ref(false);
  /** Whom to ask for a review, among those CODEOWNERS names. Nobody unless picked: they are told. */
  const picked = ref<string[]>([]);
  const suggested = computed(() => draft.value?.reviewers ?? []);
  function pick(name: string, yes: boolean) {
    picked.value = yes ? [...picked.value, name] : picked.value.filter((n) => n !== name);
  }
  /** Push the commits the remote lacks first; asked when the branch is there but behind. */
  const push = ref(true);
  /** The title or description was edited: a new base keeps them. */
  const touched = ref(kept.restored.value);
  kept.follow(() => (touched.value && (title.value || body.value) ? { title: title.value, body: body.value } : null));
  const loading = ref(false);
  const busy = ref(false);
  /** What runs now, in the footer. */
  const step = ref("");
  const error = ref<string | null>(null);

  /** The title and description worked out from the commits. */
  function fill() {
    title.value = draft.value?.title ?? "";
    body.value = draft.value?.body ?? "";
  }
  function startOver() {
    kept.restored.value = false;
    touched.value = false;
    fill();
  }

  const token = newest();
  watch(
    base,
    async (b) => {
      const mine = token.begin();
      loading.value = true;
      error.value = null;
      try {
        const d = await forge.prDraft(branch, b);
        if (!mine()) return;
        draft.value = d;
        if (!touched.value) fill();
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
    () => !busy.value && !loading.value && !!draft.value && draft.value.commits > 0,
  );
  const form = formCheck((asked) => ({ title: asked && !title.value.trim() && t("common.needed") }));

  // What the push before it would send.
  const outgoing = useOutgoing(branch);
  watch(needsPush, (yes) => yes && !outgoing.receipt && void outgoing.load(), { immediate: true });

  async function submit() {
    if (!draft.value || !form.passes()) return;
    busy.value = true;
    error.value = null;
    try {
      if (needsPush.value) {
        step.value = t("dialogs.createPr.pushing", { branch });
        await forge.pushBranch(branch);
      }
      step.value = t("dialogs.createPr.opening", { ...forge.words });
      const reviewers = suggested.value.map((r) => r.name).filter((n) => picked.value.includes(n));
      await forge.createPr(branch, base.value, { title: title.value, body: body.value, draft: asDraft.value, reviewers }, () => {
        kept.used();
        close();
      });
    } catch (e) {
      error.value = errorText(e);
    } finally {
      busy.value = false;
      step.value = "";
    }
  }

  return reactive({
    wrong: form.wrong,
    outgoing,
    branch,
    bases,
    repoName,
    base,
    draft,
    title,
    body,
    asDraft,
    picked,
    suggested,
    pick,
    push,
    canSkipPush,
    touched,
    restored: kept.restored,
    startOver,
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
