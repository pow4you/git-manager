import { computed, onMounted, reactive, ref } from "vue";
import type { Profile } from "@/api";
import { useAccountsVM } from "@/viewmodels/accounts";
import { api, errorText } from "@/api";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { useForgeVM } from "@/viewmodels/forge";
import { useReposStore } from "@/stores/repos";
import { dialogContext, dialogTask } from "../shared/dialogContext";

/** New repository: where, its name, .gitignore, README and profile, and creating it. */
function create(request: DialogRequest<"newRepo">) {
  const dialogs = useDialogsStore();
  const repos = useReposStore();
  const { busy, error, run } = dialogTask();

  const parent = ref(repos.defaultParent);
  const name = ref("");
  const gitignore = ref("");
  const readme = ref(true);
  const profile = ref("");
  const profiles = ref<Profile[]>([]);
  const templates = ref<string[]>([]);
  const templateError = ref<string | null>(null);

  onMounted(async () => {
    if (!parent.value) parent.value = await repos.suggestedParent();
    try {
      profiles.value = await useAccountsVM().listProfiles();
      profile.value = useForgeVM().identity?.profile ?? profiles.value[0]?.id ?? "";
    } catch (e) {
      error.value = errorText(e);
    }
    try {
      templates.value = await api.gitignoreTemplates();
    } catch (e) {
      templateError.value = errorText(e);
    }
  });

  const sep = computed(() => (parent.value.includes("\\") ? "\\" : "/"));
  const target = computed(() => `${parent.value.replace(/[\\/]+$/, "")}${sep.value}${name.value.trim()}`);
  const nameProblem = computed(() => {
    const n = name.value.trim();
    if (!n) return null;
    if (/[<>:"/\\|?*]/.test(n) || n === "." || n === ".." || n.endsWith(".")) return t("dialogs.newRepo.badName", { name: n });
    return null;
  });
  const chosen = computed(() => profiles.value.find((p) => p.id === profile.value) ?? null);
  const canSubmit = computed(() => !busy.value && !!name.value.trim() && !nameProblem.value);

  const close = () => dialogs.close(request);
  async function submit() {
    if (!canSubmit.value) return;
    await run(async () => {
      const added = await api.createRepo(parent.value, name.value, gitignore.value || null, readme.value, profile.value || null);
      close();
      await repos.created(added, "created");
    });
  }

  return reactive({
    busy,
    error,
    parent,
    name,
    gitignore,
    readme,
    profile,
    profiles,
    templates,
    templateError,
    target,
    nameProblem,
    chosen,
    canSubmit,
    close,
    submit,
  });
}

const context = dialogContext<ReturnType<typeof create>>("newRepo");
export const provideNewRepo = (request: DialogRequest<"newRepo">) => context.provide(create(request));
export const useNewRepo = context.use;
