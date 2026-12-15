import { computed, reactive, ref } from "vue";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { useGithubStore } from "@/stores/github";
import { useNoticesStore } from "@/stores/notices";
import { useReposStore } from "@/stores/repos";
import { dialogContext, dialogTask } from "../shared/dialogContext";
import { createFilesForm, provideFilesForm, STOPPED } from "./files";

/** Attach files: files from this computer onto a draft release, with progress and Stop. */
function create(request: DialogRequest<"attachFiles">) {
  const dialogs = useDialogsStore();
  const github = useGithubStore();
  const release = request.release;
  const files = provideFilesForm(
    createFilesForm(useReposStore().current?.path ?? "", ref(release.tag), () => release.files.map((f) => f.name)),
  );
  const task = dialogTask();
  const close = () => dialogs.close(request);
  const canAttach = computed(() => files.ready && !task.busy.value);

  async function submit() {
    const count = files.names.length;
    const ok = await task.run(async () => {
      const done = await files.upload(release.id);
      useNoticesStore().say(t("dialogs.attachFiles.done", { n: count, name: done.name }, count), { url: done.url });
    });
    // Files sent before a failure or a stop stay on the release, so the list is read again.
    void github.load();
    if (ok) close();
    else if (task.error.value === STOPPED) task.error.value = t("dialogs.attachFiles.stopped");
  }

  return reactive({ release, files, busy: task.busy, error: task.error, canAttach, close, submit });
}

const context = dialogContext<ReturnType<typeof create>>("attachFiles");
export const provideAttachFiles = (request: DialogRequest<"attachFiles">) => context.provide(create(request));
export const useAttachFiles = context.use;
