import { computed, onMounted, reactive, ref, watch } from "vue";
import type { Profile, PublishInfo } from "@/api";
import { useAccountsVM } from "@/viewmodels/accounts";
import { api, errorText } from "@/api";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { useForgeVM } from "@/viewmodels/forge";
import { useNoticesStore } from "@/stores/notices";
import { useRepoStore } from "@/stores/repo";
import { useReposStore } from "@/stores/repos";
import { dialogContext } from "../shared/dialogContext";

/**
 * Publish: the account, owner, name, description and visibility of the new GitHub repository;
 * then a confirmation that repeats what will be created, visibility first, before anything is sent.
 */
function create(request: DialogRequest<"publish">) {
  const dialogs = useDialogsStore();
  const forge = useForgeVM();
  const repoPath = useReposStore().current?.path ?? "";
  const close = () => dialogs.close(request);

  const profiles = ref<Profile[]>([]);
  // Publishing creates the repository on github.com, so only github.com accounts are offered.
  const accounts = computed(() => [
    ...new Set(profiles.value.filter((p) => (p.host || "github.com") === "github.com").map((p) => p.login).filter(Boolean)),
  ]);
  const account = ref("");
  const info = ref<PublishInfo | null>(null);
  const owner = ref("");
  const name = ref("");
  const description = ref("");
  const isPrivate = ref(true);
  const confirming = ref(false);
  const loading = ref(false);
  const busy = ref(false);
  const error = ref<string | null>(null);

  onMounted(async () => {
    try {
      profiles.value = await useAccountsVM().listProfiles();
    } catch (e) {
      error.value = errorText(e);
    }
    const login = forge.identity?.login.value ?? null;
    account.value = login && accounts.value.includes(login) ? login : (accounts.value[0] ?? "");
    if (!account.value) error.value = t("dialogs.publish.noAccount");
  });

  watch(account, async (login) => {
    if (!login) return;
    loading.value = true;
    error.value = null;
    try {
      info.value = await api.publishInfo(repoPath, login);
      owner.value = login;
      if (!name.value) name.value = info.value.name;
    } catch (e) {
      error.value = errorText(e);
      info.value = null;
    } finally {
      loading.value = false;
    }
  });

  const nameProblem = computed(() => {
    const n = name.value.trim();
    if (!n) return null;
    return /^[A-Za-z0-9._-]+$/.test(n) ? null : t("dialogs.publish.badName");
  });
  const ready = computed(() => !!info.value && !!name.value.trim() && !nameProblem.value && !loading.value);
  const full = computed(() => `${owner.value}/${name.value.trim()}`);

  async function submit() {
    if (!ready.value || busy.value) return;
    if (!confirming.value) {
      confirming.value = true;
      return;
    }
    busy.value = true;
    error.value = null;
    try {
      const result = await api.publishRepo(repoPath, account.value, owner.value, name.value, description.value, isPrivate.value);
      close();
      useNoticesStore().say(result.message, { url: result.url });
      await useRepoStore().refresh();
      await forge.load();
    } catch (e) {
      error.value = errorText(e);
      confirming.value = false;
    } finally {
      busy.value = false;
    }
  }

  return reactive({
    accounts,
    account,
    info,
    owner,
    name,
    description,
    isPrivate,
    confirming,
    busy,
    error,
    nameProblem,
    ready,
    full,
    close,
    submit,
  });
}

const context = dialogContext<ReturnType<typeof create>>("publish");
export const providePublish = (request: DialogRequest<"publish">) => context.provide(create(request));
export const usePublish = context.use;
