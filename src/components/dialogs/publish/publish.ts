import { computed, onMounted, reactive, ref, watch } from "vue";
import type { Profile } from "@/gateway/accounts";
import type { PublishInfo } from "@/gateway/repositories";
import { useAccountsVM } from "@/viewmodels/accounts";
import { errorText } from "@/format";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { useForgeVM } from "@/viewmodels/forge";
import { useRepositoriesVM } from "@/viewmodels/repositories";
import { dialogContext } from "../shared/dialogContext";
import { formCheck } from "../shared/formCheck";

/**
 * Publish: the account, owner, name, description and visibility of the new repository on
 * GitHub or GitLab;
 * then a confirmation that repeats what will be created, visibility first, before anything is sent.
 */
function create(request: DialogRequest<"publish">) {
  const dialogs = useDialogsStore();
  const forge = useForgeVM();
  const repos = useRepositoriesVM();
  const close = () => dialogs.close(request);

  const profiles = ref<Profile[]>([]);
  /** The signed-in accounts, one entry per host and login; `key` is what the select holds. */
  const accounts = computed(() => {
    const all = profiles.value.filter((p) => p.login).map((p) => ({ login: p.login, host: p.host || "github.com" }));
    return [...new Map(all.map((a) => [`${a.host}/${a.login}`, { ...a, key: `${a.host}/${a.login}` }])).values()];
  });
  const key = ref("");
  const account = computed(() => accounts.value.find((a) => a.key === key.value) ?? null);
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
    const who = forge.identity;
    const own = accounts.value.find((a) => a.login === who?.login.value && a.host === who.host);
    key.value = (own ?? accounts.value[0])?.key ?? "";
    if (!key.value) error.value = t("dialogs.publish.noAccount");
  });

  watch(key, async () => {
    const who = account.value;
    if (!who) return;
    loading.value = true;
    error.value = null;
    try {
      info.value = await repos.publishInfo(who.host, who.login);
      owner.value = who.login;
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
  const ready = computed(() => !!info.value && !loading.value);
  const form = formCheck((asked) => ({ name: nameProblem.value || (asked && !name.value.trim() && t("common.needed")) }));
  const full = computed(() => `${owner.value}/${name.value.trim()}`);
  /** The API call that makes the repository, for the command line. */
  const apiCall = computed(() => {
    if (info.value?.kind === "gitlab") return "POST /projects";
    return `POST ${owner.value === account.value?.login ? "/user/repos" : `/orgs/${owner.value}/repos`}`;
  });

  async function submit() {
    const who = account.value;
    if (!who || !ready.value || busy.value || !form.passes()) return;
    if (!confirming.value) {
      confirming.value = true;
      return;
    }
    busy.value = true;
    error.value = null;
    try {
      await repos.publishRepo(
        { ...who, owner: owner.value, name: name.value, description: description.value, private: isPrivate.value },
        close,
      );
    } catch (e) {
      error.value = errorText(e);
      confirming.value = false;
    } finally {
      busy.value = false;
    }
  }

  return reactive({
    accounts,
    key,
    account,
    apiCall,
    info,
    owner,
    name,
    description,
    isPrivate,
    confirming,
    busy,
    error,
    wrong: form.wrong,
    ready,
    full,
    close,
    submit,
  });
}

const context = dialogContext<ReturnType<typeof create>>("publish");
export const providePublish = (request: DialogRequest<"publish">) => context.provide(create(request));
export const usePublish = context.use;
