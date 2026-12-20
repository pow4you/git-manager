import { computed, reactive, ref } from "vue";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { useNoticesStore } from "@/stores/notices";
import { dialogContext, dialogTask } from "../shared/dialogContext";
import { useBranchesVM } from "@/viewmodels/branches";
import { useSyncVM } from "@/viewmodels/sync";
import { useRepositoriesVM } from "@/viewmodels/repositories";

/** Parent: the branch a branch is grouped under (or none), and saving it. Only the grouping changes. */
function create(request: DialogRequest<"parent">) {
  const dialogs = useDialogsStore();
  const repositories = useRepositoriesVM();
  const { busy, error, run } = dialogTask();

  const branch = request.branch;
  /** Local branch to its parent branch. */
  const parents = computed(() => useBranchesVM().branchInfo?.parents ?? {});
  const current = parents.value[branch] ?? "";
  const parent = ref(current);

  /** Everything under the branch, which cannot become its parent. */
  const below = computed(() => {
    const out = new Set<string>([branch]);
    let grew = true;
    while (grew) {
      grew = false;
      for (const [c, p] of Object.entries(parents.value))
        if (out.has(p) && !out.has(c)) {
          out.add(c);
          grew = true;
        }
    }
    return out;
  });
  const options = computed(() => useBranchesVM().localBranches.filter((b) => !below.value.has(b)));

  const close = () => dialogs.close(request);
  async function submit() {
    const path = repositories.current?.path;
    if (!path) return;
    await run(async () => {
      await useBranchesVM().setParent(path, branch, parent.value || null);
      close();
      useNoticesStore().say(
        parent.value
          ? t("dialogs.parent.nowUnder", { branch, parent: parent.value })
          : t("dialogs.parent.backAtTop", { branch }),
      );
      void useSyncVM().refresh();
    });
  }

  return reactive({ busy, error, branch, current, parent, options, close, submit });
}

const context = dialogContext<ReturnType<typeof create>>("parent");
export const provideParent = (request: DialogRequest<"parent">) => context.provide(create(request));
export const useParent = context.use;
