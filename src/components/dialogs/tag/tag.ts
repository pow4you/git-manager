import { computed, reactive, ref, watch } from "vue";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { useRepositoriesVM } from "@/viewmodels/repositories";
import { useTagsVM } from "@/viewmodels/tags";
import { dialogContext, dialogTask } from "../shared/dialogContext";
import { typedText } from "../shared/typedText";
import { shortSha } from "@/format";
import { newest } from "@/newest";
import { formCheck } from "../shared/formCheck";
import { t } from "@/i18n";

/** New tag: its name, whether it is annotated and with what message, and pushing it. */
function create(request: DialogRequest<"tag">) {
  const dialogs = useDialogsStore();
  const tags = useTagsVM();
  const { busy, error, run } = dialogTask();

  const suggested = tags.nextName();
  /** Null where nothing was typed. */
  const kept = typedText<{ name: string | null; message: string | null }>("tag", useRepositoriesVM().current?.path ?? "", request.target);
  const name = ref(kept.saved?.name ?? suggested);
  const annotated = ref(true);
  const message = ref(kept.saved?.message ?? name.value);
  const messageEdited = ref(!!kept.saved?.message);
  kept.follow(() => {
    const typed = { name: name.value && name.value !== suggested ? name.value : null, message: (messageEdited.value && message.value) || null };
    return typed.name || typed.message ? typed : null;
  });
  function startOver() {
    kept.restored.value = false;
    messageEdited.value = false;
    name.value = suggested;
    message.value = suggested;
  }
  const pushTo = tags.mainRemote;
  const push = ref(false);

  // The message follows the name until it is typed in.
  watch(name, (n) => {
    if (!messageEdited.value) message.value = n;
  });
  function editMessage(text: string) {
    messageEdited.value = true;
    message.value = text;
  }

  const nameProblem = ref<string | null>(null);
  const token = newest();
  watch(
    name,
    async (n) => {
      const mine = token.begin();
      try {
        const p = await tags.nameProblem(n);
        if (mine()) nameProblem.value = p;
      } catch {
        if (mine()) nameProblem.value = null;
      }
    },
    { immediate: true },
  );

  const short = shortSha(request.target);
  const command = computed(() => {
    const n = name.value.trim() || "<name>";
    const tag = annotated.value ? `git tag -a ${n} -m "${message.value.trim() || n}" ${short}` : `git tag ${n} ${short}`;
    return push.value && pushTo ? `${tag}\ngit push ${pushTo} refs/tags/${n}` : tag;
  });
  const form = formCheck((asked) => ({ name: nameProblem.value || (asked && !name.value.trim() && t("common.needed")) }));

  const close = () => dialogs.close(request);
  async function submit() {
    if (busy.value || !form.passes()) return;
    const n = name.value.trim();
    await run(async () => {
      const done = await tags.createTag(n, request.target, annotated.value ? message.value.trim() || n : "");
      if (done === null) return;
      kept.used();
      close();
      await tags.created(done, n, push.value ? pushTo : null);
    });
  }

  return reactive({
    busy,
    error,
    label: request.label ?? short,
    name,
    annotated,
    message,
    restored: kept.restored,
    startOver,
    pushTo,
    push,
    wrong: form.wrong,
    command,
    editMessage,
    close,
    submit,
  });
}

const context = dialogContext<ReturnType<typeof create>>("tag");
export const provideTag = (request: DialogRequest<"tag">) => context.provide(create(request));
export const useTag = context.use;
