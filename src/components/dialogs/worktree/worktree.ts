import { computed, reactive, ref, watch } from "vue";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { useWorktreesVM } from "@/viewmodels/worktrees";
import { dialogContext, dialogTask } from "../shared/dialogContext";
import { shortSha } from "@/format";
import { newest } from "@/newest";
import { formCheck } from "../shared/formCheck";
import { t } from "@/i18n";

/** New worktree: from what, with which new branch if any, into which folder. */
function create(request: DialogRequest<"worktree">) {
  const dialogs = useDialogsStore();
  const worktrees = useWorktreesVM();
  const { busy, error, run } = dialogTask();

  const start = request.start;
  /** `taken`: a local branch that is checked out here or in another worktree: git needs a new branch. */
  const { local, remote, taken, remoteOnly } = worktrees.startOf(start);

  const newBranch = ref(taken || remoteOnly);
  const branchName = ref(remote ? remote.branch : taken ? `${start}-2` : "");
  const folder = ref("");
  const folderEdited = ref(false);
  const openAfter = ref(false);

  /** What the new folder is named after: the new branch, else what is checked out. */
  const folderFor = computed(() => (newBranch.value && branchName.value.trim()) || local?.branch || remote?.branch || shortSha(start));
  const folderToken = newest();
  watch(
    folderFor,
    async (name) => {
      if (folderEdited.value) return;
      const mine = folderToken.begin();
      try {
        const path = await worktrees.defaultPath(name);
        if (path !== null && mine() && !folderEdited.value) folder.value = path;
      } catch {
        // Leave the field for the user.
      }
    },
    { immediate: true },
  );
  function editFolder(path: string) {
    folderEdited.value = true;
    folder.value = path;
  }

  const detached = computed(() => !newBranch.value && !local);
  const command = computed(() => {
    const path = folder.value.trim() || "<folder>";
    const quoted = /\s/.test(path) ? `"${path}"` : path;
    if (newBranch.value) return `git worktree add -b ${branchName.value.trim() || "<name>"} ${quoted} ${start}`;
    return `git worktree add ${detached.value ? "--detach " : ""}${quoted} ${start}`;
  });
  const form = formCheck((asked) => ({
    branch: asked && newBranch.value && !branchName.value.trim() && t("common.needed"),
    folder: asked && !folder.value.trim() && t("common.needed"),
  }));

  const close = () => dialogs.close(request);
  async function submit() {
    if (busy.value || !form.passes()) return;
    const path = folder.value.trim();
    await run(async () => {
      const message = await worktrees.add(path, start, newBranch.value ? branchName.value.trim() : null);
      if (message === null) return;
      close();
      await worktrees.added(message, path, openAfter.value);
    });
  }

  return reactive({
    busy,
    error,
    start,
    label: request.label ?? start,
    taken,
    detached,
    newBranch,
    branchName,
    folder,
    openAfter,
    command,
    wrong: form.wrong,
    editFolder,
    close,
    submit,
  });
}

const context = dialogContext<ReturnType<typeof create>>("worktree");
export const provideWorktree = (request: DialogRequest<"worktree">) => context.provide(create(request));
export const useWorktree = context.use;
