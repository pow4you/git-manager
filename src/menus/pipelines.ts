// The Pipelines section's + menu: make a pipeline on the forge's web page, or as a file in the
// repository (GitHub: a workflow from a starter; GitLab: .gitlab-ci.yml, opened if it exists).
import { FileCodeIcon, FilePlusIcon, GlobeIcon } from "@lucide/vue";
import { t } from "@/i18n";
import { useDialogsStore } from "@/stores/dialogs";
import { useForgeVM } from "@/viewmodels/forge";
import { useMenuStore } from "@/stores/menu";
import { useNoticesStore } from "@/stores/notices";
import type { MenuEntry } from "./types";
import { useRepositoriesVM } from "@/viewmodels/repositories";

const GITLAB_CI = ".gitlab-ci.yml";

export async function openNewPipelineMenu(x: number, y: number) {
  const forge = useForgeVM();
  const fr = forge.status?.repo;
  const path = useRepositoriesVM().current?.path;
  if (!fr || !path) return;
  const gitlab = fr.kind === "gitlab";
  const web = gitlab ? `${fr.webUrl}/-/ci/editor` : `${fr.webUrl}/actions/new`;
  const ciFile = gitlab && (await forge.pipelineChoices().then((c) => c.ciFile, () => false));

  async function createFile() {
    try {
      await forge.createWorkflow("");
    } catch (e) {
      useNoticesStore().fail(e);
    }
  }

  const file: MenuEntry = !gitlab
    ? { icon: FilePlusIcon, label: t("menus.pipelines.newWorkflow"), hint: t("menus.pipelines.newWorkflowHint"), run: () => useDialogsStore().open("newWorkflow") }
    : ciFile
      ? { icon: FileCodeIcon, label: t("menus.pipelines.openCi", { file: GITLAB_CI }), run: () => void forge.openFile(GITLAB_CI) }
      : { icon: FilePlusIcon, label: t("menus.pipelines.newCi", { file: GITLAB_CI }), hint: t("menus.pipelines.newCiHint"), run: () => void createFile() };
  useMenuStore().open(x, y, t("menus.pipelines.title"), [
    { icon: GlobeIcon, label: t("menus.pipelines.onWeb", { forge: forge.words.forge }), command: web, run: () => forge.open(web) },
    file,
  ]);
}
