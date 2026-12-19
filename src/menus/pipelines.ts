// The Pipelines section's + menu: make a pipeline on the forge's web page, or as a file in the
// repository (GitHub: a workflow from a starter; GitLab: .gitlab-ci.yml, opened if it exists).
import { FileCodeIcon, FilePlusIcon, GlobeIcon } from "@lucide/vue";
import { api } from "@/api";
import { t } from "@/i18n";
import { useDialogsStore } from "@/stores/dialogs";
import { useForgeStore } from "@/stores/forge";
import { useMenuStore } from "@/stores/menu";
import { useNoticesStore } from "@/stores/notices";
import { useRepoStore } from "@/stores/repo";
import { useReposStore } from "@/stores/repos";
import type { MenuEntry } from "./types";

const GITLAB_CI = ".gitlab-ci.yml";

export async function openNewPipelineMenu(x: number, y: number) {
  const forge = useForgeStore();
  const notices = useNoticesStore();
  const fr = forge.status?.repo;
  const path = useReposStore().current?.path;
  if (!fr || !path) return;
  const gitlab = fr.kind === "gitlab";
  const web = gitlab ? `${fr.webUrl}/-/ci/editor` : `${fr.webUrl}/actions/new`;
  const ciFile = gitlab && (await api.pipelineChoices(path).then((c) => c.ciFile, () => false));

  async function createFile() {
    try {
      const rel = await api.createWorkflow(path!, "");
      notices.say(t("dialogs.newWorkflow.created", { file: rel }));
      void useRepoStore().refresh();
      await api.openInIde(path!, rel);
    } catch (e) {
      notices.fail(e);
    }
  }

  const file: MenuEntry = !gitlab
    ? { icon: FilePlusIcon, label: t("menus.pipelines.newWorkflow"), hint: t("menus.pipelines.newWorkflowHint"), run: () => useDialogsStore().open("newWorkflow") }
    : ciFile
      ? { icon: FileCodeIcon, label: t("menus.pipelines.openCi", { file: GITLAB_CI }), run: () => void api.openInIde(path, GITLAB_CI).catch((e) => notices.fail(e)) }
      : { icon: FilePlusIcon, label: t("menus.pipelines.newCi", { file: GITLAB_CI }), hint: t("menus.pipelines.newCiHint"), run: () => void createFile() };
  useMenuStore().open(x, y, t("menus.pipelines.title"), [
    { icon: GlobeIcon, label: t("menus.pipelines.onWeb", { forge: forge.words.forge }), command: web, run: () => forge.open(web) },
    file,
  ]);
}
