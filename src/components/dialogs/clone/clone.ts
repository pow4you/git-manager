import { computed, onBeforeUnmount, onMounted, reactive, ref, watch } from "vue";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { CloneProgress, Profile, RemoteRepo } from "@/api";
import { api, errorText } from "@/api";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { useReposStore } from "@/stores/repos";
import { dialogContext } from "../shared/dialogContext";

/** Folder name for a URL: the last path segment without .git. */
const folderFor = (u: string) =>
  u
    .trim()
    .replace(/[\\/]+$/, "")
    .split(/[\\/:]/)
    .pop()
    ?.replace(/\.git$/, "") ?? "";

/** How long ago a repository was pushed to, from an ISO date. */
export function age(iso: string) {
  if (!iso) return "";
  const days = Math.floor((Date.now() - Date.parse(iso)) / 86400000);
  if (days < 1) return t("dialogs.clone.age.today");
  if (days < 30) return t("dialogs.clone.age.days", { n: days });
  if (days < 365) return t("dialogs.clone.age.months", { n: Math.floor(days / 30) });
  return t("dialogs.clone.age.years", { n: Math.floor(days / 365) });
}

/**
 * Clone: from the signed-in accounts' repository lists or from a pasted URL, into a folder, with
 * progress.
 */
function create(request: DialogRequest<"clone">) {
  const dialogs = useDialogsStore();
  const repoList = useReposStore();
  const close = () => dialogs.close(request);

  const tab = ref<"github" | "url">("github");
  const parent = ref(repoList.defaultParent);
  const folder = ref("");
  const url = ref("");
  const login = ref("");
  const profiles = ref<Profile[]>([]);
  const accounts = computed(() => [...new Set(profiles.value.map((p) => p.login).filter(Boolean))]);

  const repos = ref<RemoteRepo[]>([]);
  const listErrors = ref<string[]>([]);
  const loading = ref(false);
  const query = ref("");
  const selected = ref<RemoteRepo | null>(null);

  const busy = ref(false);
  const progress = ref<CloneProgress | null>(null);
  const error = ref<string | null>(null);
  let unlisten: UnlistenFn | null = null;

  onMounted(async () => {
    try {
      profiles.value = await api.listProfiles();
      login.value = accounts.value[0] ?? "";
    } catch (e) {
      error.value = errorText(e);
    }
    if (!accounts.value.length) {
      tab.value = "url";
      return;
    }
    loading.value = true;
    try {
      const list = await api.remoteRepos();
      repos.value = list.repos;
      listErrors.value = list.errors;
    } catch (e) {
      listErrors.value = [errorText(e)];
    } finally {
      loading.value = false;
    }
  });
  onBeforeUnmount(() => unlisten?.());

  const filtered = computed(() => {
    const q = query.value.trim().toLowerCase();
    const list = q
      ? repos.value.filter((r) => r.fullName.toLowerCase().includes(q) || r.description.toLowerCase().includes(q))
      : repos.value;
    return list.slice(0, 200);
  });

  function pick(r: RemoteRepo) {
    selected.value = r;
    folder.value = r.fullName.split("/").pop() ?? "";
  }

  // Typing a URL suggests the folder until the folder is edited by hand.
  let autoFolder = "";
  watch(url, (u) => {
    if (tab.value !== "url") return;
    if (!folder.value || folder.value === autoFolder) folder.value = autoFolder = folderFor(u);
  });

  const source = computed(() =>
    tab.value === "github"
      ? selected.value && { url: selected.value.cloneUrl, login: selected.value.account }
      : url.value.trim() && { url: url.value.trim(), login: login.value || null },
  );
  const sep = computed(() => (parent.value.includes("\\") ? "\\" : "/"));
  const target = computed(() => `${parent.value.replace(/[\\/]+$/, "")}${sep.value}${folder.value.trim()}`);

  async function submit() {
    const s = source.value;
    if (busy.value || !s) return;
    busy.value = true;
    error.value = null;
    progress.value = { phase: t("dialogs.clone.connecting"), percent: 0, overall: 0 };
    try {
      unlisten ??= await listen<CloneProgress>("clone-progress", (e) => (progress.value = e.payload));
      const added = await api.cloneRepo(s.url, parent.value, folder.value, s.login);
      close();
      await repoList.created(added, "cloned");
    } catch (e) {
      error.value = errorText(e);
      progress.value = null;
    } finally {
      busy.value = false;
    }
  }

  return reactive({
    tab,
    parent,
    folder,
    url,
    login,
    accounts,
    listErrors,
    loading,
    query,
    selected,
    busy,
    progress,
    error,
    filtered,
    source,
    target,
    pick,
    close,
    submit,
  });
}

const context = dialogContext<ReturnType<typeof create>>("clone");
export const provideClone = (request: DialogRequest<"clone">) => context.provide(create(request));
export const useClone = context.use;
