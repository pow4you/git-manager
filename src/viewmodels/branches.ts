// View-model: branches: list, create, rename, delete, parents, naming, Clean up. Started early with
// reloading the branch list, which forge needs; the rest of the group moves here with its step.
import { defineStore } from "pinia";
import { branchesApi } from "@/gateway/branches";
import { useRepoStore } from "@/stores/repo";

export const useBranchesVM = defineStore("branchesVM", () => {
  const repo = useRepoStore();

  /** Reloads the branches only; `still` says whether the answer is still wanted when it comes. */
  async function reloadBranchInfo(path: string, still: () => boolean = () => true) {
    const fresh = await branchesApi.listBranches(path);
    if (still()) repo.branchInfo = fresh;
  }

  /** Branch names a naming pattern makes from these commit subjects. */
  const branchNamePreview = (pattern: string, words: number, subjects: string[]) =>
    branchesApi.branchNamePreview(pattern, words, subjects);

  return { reloadBranchInfo, branchNamePreview };
});
