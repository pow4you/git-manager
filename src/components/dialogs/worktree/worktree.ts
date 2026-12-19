import { computed, reactive, ref, watch } from "vue";
import { api } from "@/api";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { useNoticesStore } from "@/stores/notices";
import { useRepoStore } from "@/stores/repo";
import { useReposStore } from "@/stores/repos";
import { useWorktreesStore } from "@/stores/worktrees";
import { dialogContext, dialogTask } from "../shared/dialogContext";
import { newest } from "@/newest";

/** New worktree: from what, with which new branch if any, into which folder. */
function create(request: DialogRequest<"worktree">) {
  const dialogs = useDialogsStore();
  const repo = useRepoStore();
  const repos = useReposStore();
  const worktrees = useWorktreesStore();
  const { busy, error, run } = dialogTask();

  const start = request.start;
  const branches = repo.branchInfo?.branches ?? [];
  const local = branches.find((b) => b.kind === "local" && b.branch === start);
  const remote = branches.find((b) => b.kind === "remote" && b.name === start);
  /** A local branch that is checked out here or in another worktree: git needs a new branch. */
  const taken = !!local && (local.isHead || worktrees.byBranch.has(start));

  const newBranch = ref(taken || (!!remote && !branches.some((b) => b.kind === "local" && b.branch === remote.branch)));
  const branchName = ref(remote ? remote.branch : taken ? `${start}-2` : "");
  const folder = ref("");
  const folderEdited = ref(false);
  const openAfter = ref(false);

  /** What the new folder is named after: the new branch, else what is checked out. */
  const folderFor = computed(() => (newBranch.value && branchName.value.trim()) || local?.branch || remote?.branch || start.slice(0, 7));
  const folderToken = newest();
  watch(
    folderFor,
    async (name) => {
      if (folderEdited.value || !repos.current) return;
      const mine = folderToken.begin();
      try {
        const path = await api.worktreeDefaultPath(repos.current.path, name);
        if (mine() && !folderEdited.value) folder.value = path;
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
  const problem = computed(() => (newBranch.value && !branchName.value.trim() ? "branch" : !folder.value.trim() ? "folder" : null));

  const close = () => dialogs.close(request);
  async function submit() {
    const current = repos.current;
    if (busy.value || !current || problem.value) return;
    const path = folder.value.trim();
    await run(async () => {
      const message = await api.addWorktree(current.path, path, start, newBranch.value ? branchName.value.trim() : null);
      close();
      useNoticesStore().say(message);
      await repo.refresh();
      if (openAfter.value) {
        const made = worktrees.list.find((w) => w.path.replace(/\\/g, "/") === path.replace(/\\/g, "/"));
        await worktrees.open(made ?? { path, name: path.split(/[\\/]/).pop() ?? path });
      }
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
    problem,
    editFolder,
    close,
    submit,
  });
}

const context = dialogContext<ReturnType<typeof create>>("worktree");
export const provideWorktree = (request: DialogRequest<"worktree">) => context.provide(create(request));
export const useWorktree = context.use;
