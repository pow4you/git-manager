import { computed, onMounted, reactive, ref } from "vue";
import type { Profile } from "@/gateway/accounts";
import { useAccountsVM } from "@/viewmodels/accounts";
import { errorText } from "@/format";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { useForgeVM } from "@/viewmodels/forge";
import { useRepositoriesVM } from "@/viewmodels/repositories";
import { dialogContext, dialogTask } from "../shared/dialogContext";
import { formCheck } from "../shared/formCheck";

/** New repository: where, its name, .gitignore, README and profile, and creating it. */
function create(request: DialogRequest<"newRepo">) {
  const dialogs = useDialogsStore();
  const repos = useRepositoriesVM();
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
      templates.value = await repos.gitignoreTemplates();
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
  const form = formCheck((asked) => ({
    parent: asked && !parent.value.trim() && t("common.needed"),
    name: nameProblem.value || (asked && !name.value.trim() && t("common.needed")),
  }));

  const close = () => dialogs.close(request);
  async function submit() {
    if (busy.value || !form.passes()) return;
    await run(async () => {
      await repos.createRepo(parent.value, name.value, gitignore.value || null, readme.value, profile.value || null, close);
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
    wrong: form.wrong,
    chosen,
    close,
    submit,
  });
}

const context = dialogContext<ReturnType<typeof create>>("newRepo");
export const provideNewRepo = (request: DialogRequest<"newRepo">) => context.provide(create(request));
export const useNewRepo = context.use;
