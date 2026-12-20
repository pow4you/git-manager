import { computed, reactive, ref } from "vue";
import type { RunChoices } from "@/gateway/forge";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { useForgeVM } from "@/viewmodels/forge";
import { dialogContext, dialogTask } from "../shared/dialogContext";
import { useBranchesVM } from "@/viewmodels/branches";
import { useRepositoriesVM } from "@/viewmodels/repositories";

/** Run pipeline: which workflow (GitHub) on which of the forge's branches. */
function create(request: DialogRequest<"runPipeline">) {
  const dialogs = useDialogsStore();
  const forge = useForgeVM();
  const repositories = useRepositoriesVM();
  const { busy, error, run } = dialogTask();

  const choices = ref<RunChoices | null>(null);
  const workflow = ref("");
  const branch = ref("");
  const fr = computed(() => forge.status?.repo ?? null);
  const gitlab = computed(() => fr.value?.kind === "gitlab");

  // The choices come from the work tree and remote-tracking branches: quick, no request.
  if (repositories.current)
    void run(async () => {
      const c = await forge.pipelineChoices();
      choices.value = c;
      workflow.value = c.workflows[0]?.file ?? "";
      const wanted = [request.branch, useBranchesVM().branchInfo?.head, useBranchesVM().branchInfo?.defaultBranch];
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
    if (busy.value || !repositories.current || blocked.value) return;
    await run(() => forge.runPipeline(gitlab.value ? null : workflow.value, branch.value, close));
  }

  return reactive({ busy, error, choices, workflow, branch, gitlab, noWorkflows, noBranches, blocked, command, close, submit });
}

const context = dialogContext<ReturnType<typeof create>>("runPipeline");
export const provideRunPipeline = (request: DialogRequest<"runPipeline">) => context.provide(create(request));
