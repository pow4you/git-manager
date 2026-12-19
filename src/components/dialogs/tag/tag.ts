import { computed, reactive, ref, watch } from "vue";
import { api } from "@/api";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { useNoticesStore } from "@/stores/notices";
import { useRepoStore } from "@/stores/repo";
import { useReposStore } from "@/stores/repos";
import { useTagsStore } from "@/stores/tags";
import { nextVersion } from "@/tagVersions";
import { dialogContext, dialogTask } from "../shared/dialogContext";
import { newest } from "@/newest";

/** New tag: its name, whether it is annotated and with what message, and pushing it. */
function create(request: DialogRequest<"tag">) {
  const dialogs = useDialogsStore();
  const repo = useRepoStore();
  const repos = useReposStore();
  const tags = useTagsStore();
  const { busy, error, run } = dialogTask();

  const name = ref(nextVersion((repo.branchInfo?.tags ?? []).map((x) => x.name)));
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
      if (!n.trim() || !repos.current) {
        nameProblem.value = null;
        return;
      }
      try {
        const p = await api.tagNameProblem(repos.current.path, n);
        if (mine()) nameProblem.value = p;
      } catch {
        if (mine()) nameProblem.value = null;
      }
    },
    { immediate: true },
  );

  const short = request.target.slice(0, 7);
  const command = computed(() => {
    const n = name.value.trim() || "<name>";
    const tag = annotated.value ? `git tag -a ${n} -m "${message.value.trim() || n}" ${short}` : `git tag ${n} ${short}`;
    return push.value && pushTo ? `${tag}\ngit push ${pushTo} refs/tags/${n}` : tag;
  });
  const blocked = computed(() => !name.value.trim() || !!nameProblem.value);

  const close = () => dialogs.close(request);
  async function submit() {
    const current = repos.current;
    if (busy.value || !current || blocked.value) return;
    const n = name.value.trim();
    await run(async () => {
      const done = await api.createTag(current.path, n, request.target, annotated.value ? message.value.trim() || n : "");
      close();
      useNoticesStore().say(done);
      await repo.refresh();
      if (push.value && pushTo) tags.push(n, pushTo);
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
