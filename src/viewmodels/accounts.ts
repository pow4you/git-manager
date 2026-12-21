// View-model: accounts: profiles (commit name, email, GitHub or GitLab account) and signing in.
// Reads the profiles store first, asks the backend (`@/gateway/accounts`) when it has to, and
// writes what comes back into the profiles store. Views read this, never the store.
import { defineStore, storeToRefs } from "pinia";
import { computed } from "vue";
import type { Identity, Profile } from "@/gateway/accounts";
import { accountsApi } from "@/gateway/accounts";
import { errorText } from "@/format";
import { t } from "@/i18n";
import { useForgeStore } from "@/stores/forge";
import { useProfilesStore } from "@/stores/profiles";
import { useReposStore } from "@/stores/repos";
import { useSettingsStore } from "@/stores/settings";
import { useForgeVM } from "./forge";

export const useAccountsVM = defineStore("accountsVM", () => {
  const store = useProfilesStore();
  const forge = useForgeStore();
  const repos = useReposStore();
  const settings = useSettingsStore();

  // ---- state for views -----------------------------------------------------------------------

  // Writable: the Accounts forms bind to these with v-model.
  const { editing, showSignIn, loginHint, hostHint } = storeToRefs(store);
  const profiles = computed(() => store.profiles);
  const dirty = computed(() => store.dirty);
  const busy = computed(() => store.busy);
  const error = computed(() => store.error);
  const info = computed(() => store.info);
  const signingIn = computed(() => store.signingIn);
  const emailChoices = computed(() => store.emailChoices);

  /** Hosts an account can be on: GitHub, GitLab, and the self-hosted ones in Settings. */
  const hosts = computed(() => ["github.com", "gitlab.com", ...Object.keys(settings.values.forgeHosts)]);
  /** The first profile with an account: the toolbar shows it when no repository is open. */
  const firstAccount = computed(() => store.profiles.find((p) => p.login) ?? null);

  /** Whether the open repository commits as this profile. */
  function inUse(p: Profile) {
    return forge.identity?.profile === p.id;
  }

  // ---- reading -------------------------------------------------------------------------------

  /** Starts the panel afresh and loads the profiles; with none yet, a new one is open. */
  async function start() {
    edit(null);
    store.error = null;
    store.info = null;
    store.showSignIn = false;
    store.loginHint = "";
    store.hostHint = "github.com";
    store.emailChoices = [];
    try {
      store.profiles = await accountsApi.listProfiles();
      if (!store.profiles.length) startNew();
    } catch (e) {
      store.error = errorText(e);
    }
  }

  /** Loads the list only (the toolbar's account button, before Settings was opened). */
  async function load() {
    try {
      store.profiles = await accountsApi.listProfiles();
    } catch {
      // The button falls back to "Sign in"; Settings shows the error.
    }
  }

  /** Who commits in a repository, and with which profile and account. */
  function repoIdentity(repo: string): Promise<Identity> {
    return accountsApi.repoIdentity(repo);
  }

  /** Loads the list if nothing has yet. */
  function loadOnce() {
    if (!store.profiles.length) void load();
  }

  /** The profiles, fresh from the backend, for a dialog that picks one; throws what the backend says. */
  async function listProfiles(): Promise<Profile[]> {
    store.profiles = await accountsApi.listProfiles();
    return store.profiles;
  }

  // ---- editing -------------------------------------------------------------------------------

  /** Opens a profile for editing (a copy); null closes the form. */
  function edit(p: Profile | null) {
    store.editing = p ? { ...p } : null;
    store.original = p ? JSON.stringify(p) : "";
  }

  /** A new profile, prefilled from what the repository uses now, so the first one is one click away. */
  function startNew() {
    const id = forge.identity;
    edit({
      id: "",
      label: "",
      name: id?.name.value ?? "",
      email: id?.email.value ?? "",
      login: id?.login.value ?? "",
      host: id?.host ?? "github.com",
    });
  }

  // ---- commands ------------------------------------------------------------------------------

  /** The repository's identity changed: show it, and reload GitHub for the account it uses. */
  function identityChanged(id: Identity) {
    useForgeVM().identityChanged(id);
  }

  async function run(action: (repo: string) => Promise<void>): Promise<boolean> {
    const repo = repos.current?.path;
    if (!repo) return false;
    store.busy = true;
    store.error = null;
    store.info = null;
    try {
      await action(repo);
      return true;
    } catch (e) {
      store.error = errorText(e);
      return false;
    } finally {
      store.busy = false;
    }
  }

  const save = () =>
    run(async (repo) => {
      store.profiles = await accountsApi.saveProfile(store.editing!);
      edit(null);
      identityChanged(await accountsApi.repoIdentity(repo));
    });

  const remove = (p: Profile) =>
    run(async (repo) => {
      store.profiles = await accountsApi.deleteProfile(p.id);
      identityChanged(await accountsApi.repoIdentity(repo));
    });

  const use = (p: Profile) =>
    run(async (repo) => {
      identityChanged(await accountsApi.useProfile(repo, p.id));
      const name = repos.current?.name ?? "";
      store.info = p.login
        ? t("settings.accounts.usedWithLogin", { repo: name, name: p.name, email: p.email, login: p.login, host: p.host })
        : t("settings.accounts.used", { repo: name, name: p.name, email: p.email });
    });

  const signIn = () =>
    run(async (repo) => {
      await useForgeVM().signInAgain(repo);
      store.info = t("settings.accounts.signedInAgain", { login: forge.identity?.login.value ?? "" });
    });

  async function addAccount() {
    store.signingIn = true;
    store.error = null;
    store.info = null;
    try {
      const a = await accountsApi.addForgeAccount(store.hostHint.trim(), store.loginHint);
      store.showSignIn = false;
      store.loginHint = "";
      const existing = store.profiles.find(
        (p) => p.login.toLowerCase() === a.login.toLowerCase() && p.host.toLowerCase() === a.host.toLowerCase(),
      );
      if (existing) {
        store.info = t("settings.accounts.alreadyUsed", { login: a.login, label: existing.label });
        return;
      }
      edit(null);
      store.editing = { id: "", label: a.login, name: a.name, email: a.noreply, login: a.login, host: a.host };
      store.emailChoices = [a.noreply, ...a.emails];
      store.info = t("settings.accounts.signedIn", { login: a.login });
    } catch (e) {
      store.error = errorText(e);
    } finally {
      store.signingIn = false;
    }
  }

  /** Saves the profile being edited, if any; false when that failed. */
  const saveIfDirty = () => (store.dirty ? save() : Promise.resolve(true));

  return {
    profiles,
    editing,
    dirty,
    busy,
    error,
    info,
    signingIn,
    showSignIn,
    loginHint,
    hostHint,
    emailChoices,
    hosts,
    firstAccount,
    inUse,
    start,
    load,
    loadOnce,
    listProfiles,
    repoIdentity,
    edit,
    startNew,
    save,
    remove,
    use,
    signIn,
    addAccount,
    saveIfDirty,
  };
});
