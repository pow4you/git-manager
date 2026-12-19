import { computed, reactive, ref } from "vue";
import { api } from "@/api";
import type { RunChoices } from "@/api";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { useForgeStore } from "@/stores/forge";
import { useNoticesStore } from "@/stores/notices";
import { useRepoStore } from "@/stores/repo";
import { useReposStore } from "@/stores/repos";
import { dialogContext, dialogTask } from "../shared/dialogContext";

/** Run pipeline: which workflow (GitHub) on which of the forge's branches. */
function create(request: DialogRequest<"runPipeline">) {
  const dialogs = useDialogsStore();
  const forge = useForgeStore();
  const repo = useRepoStore();
  const repos = useReposStore();
  const { busy, error, run } = dialogTask();

  const choices = ref<RunChoices | null>(null);
  const workflow = ref("");
  const branch = ref("");
  const fr = computed(() => forge.status?.repo ?? null);
  const gitlab = computed(() => fr.value?.kind === "gitlab");

  // The choices come from the work tree and remote-tracking branches: quick, no request.
  const path = repos.current?.path;
  if (path)
    void run(async () => {
      const c = await api.pipelineChoices(path);
      choices.value = c;
      workflow.value = c.workflows[0]?.file ?? "";
      const wanted = [request.branch, repo.branchInfo?.head, repo.branchInfo?.defaultBranch];
      branch.value = wanted.find((b) => !!b && c.branches.includes(b)) ?? c.branches[0] ?? "";
    });

  const noWorkflows = computed(() => !!choices.value && !gitlab.value && choices.value.workflows.length === 0);
  const noBranches = computed(() => !!choices.value && choices.value.branches.length === 0);
  const blocked = computed(() => !choices.value || !branch.value || (!gitlab.value && !workflow.value));

  const command = computed(() => {
    const r = fr.value;
    if (!r) return "";
    const b = branch.value || "<branch>";
    if (r.kind === "gitlab") return `POST /projects/${encodeURIComponent(`${r.owner}/${r.name}`)}/pipeline  ref=${b}`;
    return `POST /repos/${r.owner}/${r.name}/actions/workflows/${workflow.value || "<workflow>"}/dispatches  ref=${b}`;
  });

  const close = () => dialogs.close(request);
  async function submit() {
    const current = repos.current;
    if (busy.value || !current || blocked.value) return;
    await run(async () => {
      const done = await api.runPipeline(current.path, gitlab.value ? null : workflow.value, branch.value);
      close();
      useNoticesStore().say(done);
      void forge.load();
    });
  }

  return reactive({ busy, error, choices, workflow, branch, gitlab, noWorkflows, noBranches, blocked, command, close, submit });
}

const context = dialogContext<ReturnType<typeof create>>("runPipeline");
export const provideRunPipeline = (request: DialogRequest<"runPipeline">) => context.provide(create(request));
