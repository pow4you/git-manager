import { computed, reactive, ref, watch } from "vue";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { useTagsVM } from "@/viewmodels/tags";
import { dialogContext, dialogTask } from "../shared/dialogContext";
import { shortSha } from "@/format";
import { newest } from "@/newest";

/** New tag: its name, whether it is annotated and with what message, and pushing it. */
function create(request: DialogRequest<"tag">) {
  const dialogs = useDialogsStore();
  const tags = useTagsVM();
  const { busy, error, run } = dialogTask();

  const name = ref(tags.nextName());
  const annotated = ref(true);
  const message = ref(name.value);
  const messageEdited = ref(false);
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
  const blocked = computed(() => !name.value.trim() || !!nameProblem.value);

  const close = () => dialogs.close(request);
  async function submit() {
    if (busy.value || blocked.value) return;
    const n = name.value.trim();
    await run(async () => {
      const done = await tags.createTag(n, request.target, annotated.value ? message.value.trim() || n : "");
      if (done === null) return;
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
    pushTo,
    push,
    nameProblem,
    command,
    blocked,
    editMessage,
    close,
    submit,
  });
}

const context = dialogContext<ReturnType<typeof create>>("tag");
export const provideTag = (request: DialogRequest<"tag">) => context.provide(create(request));
export const useTag = context.use;
