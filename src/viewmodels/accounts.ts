// View-model: accounts: profiles (commit name, email, GitHub or GitLab account) and signing in.
// Reads the profiles store first, asks the backend (`@/gateway/accounts`) when it has to, and
// writes what comes back into the profiles store. Views read this, never the store.
import { defineStore, storeToRefs } from "pinia";
import { computed } from "vue";
import type { Identity, NewAccount, Profile, Software } from "@/gateway/accounts";
import { accountsApi } from "@/gateway/accounts";
import { errorText, loginProblem } from "@/format";
import { t } from "@/i18n";
import { useForgeStore } from "@/stores/forge";
import { useProfilesStore } from "@/stores/profiles";
import { useReposStore } from "@/stores/repos";
import { useSettingsStore } from "@/stores/settings";
import { useUpdatesStore } from "@/stores/updates";
import { useAppVM } from "./app";
import { useForgeVM } from "./forge";

export const useAccountsVM = defineStore("accountsVM", () => {
  const store = useProfilesStore();
  const forge = useForgeStore();
  const repos = useReposStore();
  const settings = useSettingsStore();

  // ---- state for views -----------------------------------------------------------------------

  // Writable: the Accounts forms bind to these with v-model.
  const { editing, otherOpen, otherHost, otherKind, token, organization } = storeToRefs(store);
  const profiles = computed(() => store.profiles);
  const dirty = computed(() => store.dirty);
  const busy = computed(() => store.busy);
  const error = computed(() => store.error);
  const info = computed(() => store.info);
  const signingIn = computed(() => store.signingIn);
  const platforms = computed(() => store.platforms);
  const pending = computed(() => store.pending);
  const arrived = computed(() => store.arrived?.profile ?? null);
  const landed = computed(() => store.landed);
  const problem = computed(() => store.problem);
  const fromSignIn = computed(() => store.fromSignIn);
  /** The profiles that sign in (a new one once it was celebrated), and the ones that are only a name and an email. */
  const connected = computed(() => {
    const hidden = store.arrived?.added ? store.arrived.profile.id : null;
    return store.profiles.filter((p) => p.login && p.id !== hidden);
  });
  const identities = computed(() => store.profiles.filter((p) => !p.login));
  const emailChoices = computed(() => store.emailChoices);

  /** Hosts an account can be on: GitHub, GitLab, and the self-hosted ones in Settings. */
  const hosts = computed(() => ["github.com", "gitlab.com", "bitbucket.org", "dev.azure.com", "codeberg.org", "gitea.com", ...Object.keys(settings.values.forgeHosts)]);
  /** The first profile with an account: the toolbar shows it when no repository is open. */
  const firstAccount = computed(() => store.profiles.find((p) => p.login) ?? null);

  /** Whether the open repository commits as this profile. */
  function inUse(p: Profile) {
    return forge.identity?.profile === p.id;
  }

  /** Whether this profile's account is signed in; assumed until it is known. */
  const isSignedIn = (p: Profile) => store.signedIn?.includes(p.id) ?? true;

  // ---- reading -------------------------------------------------------------------------------

  /** Starts the panel afresh and loads the profiles and platforms. */
  async function start() {
    edit(null);
    store.error = null;
    store.info = null;
    store.problem = null;
    store.otherOpen = false;
    store.otherHost = "";
    store.token = "";
    store.emailChoices = [];
    try {
      [store.platforms, store.profiles] = await Promise.all([accountsApi.platforms(), accountsApi.listProfiles()]);
      void loadSignedIn();
    } catch (e) {
      store.error = errorText(e);
    }
  }

  /** Asks which accounts are signed in; the cards show it. */
  async function loadSignedIn() {
    try {
      store.signedIn = await accountsApi.signedIn();
    } catch {
      store.signedIn = null;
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
    store.fromSignIn = false;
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

  async function run(action: () => Promise<void>): Promise<boolean> {
    store.busy = true;
    store.error = null;
    store.info = null;
    try {
      await action();
      return true;
    } catch (e) {
      store.error = errorText(e);
      return false;
    } finally {
      store.busy = false;
    }
  }

  /** Shows who the open repository commits as now; there may be none open. */
  async function reloadIdentity() {
    const repo = repos.current?.path;
    if (repo) identityChanged(await accountsApi.repoIdentity(repo));
  }

  const save = () =>
    run(async () => {
      store.profiles = await accountsApi.saveProfile(store.editing!);
      edit(null);
      void loadSignedIn();
      await reloadIdentity();
    });

  /** Deletes a profile, and its sign-in unless another profile uses the same account. */
  const remove = (p: Profile) =>
    run(async () => {
      const shared = store.profiles.some((o) => o.id !== p.id && o.login === p.login && o.host === p.host);
      if (p.login && !shared) await accountsApi.signOut(p.host, p.login);
      store.profiles = await accountsApi.deleteProfile(p.id);
      await reloadIdentity();
    });

  const use = (p: Profile) =>
    run(async () => {
      const repo = repos.current;
      if (!repo) return;
      identityChanged(await accountsApi.useProfile(repo.path, p.id));
      store.info = p.login
        ? t("settings.accounts.usedWithLogin", { repo: repo.name, name: p.name, email: p.email, login: p.login, host: p.host })
        : t("settings.accounts.used", { repo: repo.name, name: p.name, email: p.email });
    });

  const signOut = (p: Profile) =>
    run(async () => {
      await accountsApi.signOut(p.host, p.login);
      await loadSignedIn();
      store.info = t("settings.accounts.signedOut", { login: p.login, host: p.host });
      await reloadIdentity();
    });

  // ---- signing in ----------------------------------------------------------------------------

  /** Whether Git Credential Manager is here to sign in on servers the app cannot. */
  const helper = computed(() => useUpdatesStore().tools.some((tl) => tl.id === "gcm" && !!tl.version));
  const platformOn = (host: string) => store.platforms.find((p) => p.host === host.trim().toLowerCase());

  const profileOf = (a: NewAccount) =>
    store.profiles.find((p) => p.login.toLowerCase() === a.login.toLowerCase() && p.host.toLowerCase() === a.host.toLowerCase());

  /** Shows the account that arrived; `endArrival` shows its card. */
  function celebrate(profile: Profile, added: boolean) {
    store.arrived = { profile, added };
    void loadSignedIn();
    reloadIdentity().catch((e) => (store.error = errorText(e)));
  }

  function endArrival() {
    store.landed = store.arrived?.profile.id ?? null;
    store.arrived = null;
  }

  /**
   * Runs a sign-in. Its account is found among the profiles, or saved as a new one; only when that
   * cannot be done without asking (no email address came with it) does the form open.
   */
  async function connect(host: string, signIn: () => Promise<NewAccount>) {
    store.signingIn = true;
    store.problem = null;
    store.error = null;
    store.info = null;
    store.landed = null;
    try {
      const a = await signIn();
      store.otherOpen = false;
      store.token = "";
      store.organization = "";
      const existing = profileOf(a);
      if (existing) return celebrate(existing, false);
      edit(null);
      store.emailChoices = [a.noreply, ...a.emails].filter(Boolean);
      const profile = { id: "", label: a.login, name: a.name || a.login, email: store.emailChoices[0] ?? "", login: a.login, host: a.host };
      if (profile.email) {
        try {
          store.profiles = await accountsApi.saveProfile(profile);
          const saved = profileOf(a);
          if (saved) celebrate(saved, true);
          return;
        } catch (e) {
          store.error = errorText(e);
        }
      }
      store.editing = profile;
      store.fromSignIn = true;
      store.info = t("settings.accounts.signedIn", { login: a.login });
    } catch (e) {
      const { code, details } = loginProblem(e);
      if (code !== "cancelled") store.problem = { code, details, host };
    } finally {
      store.signingIn = false;
      store.pending = null;
    }
  }

  /** Opens the form for another server or an access token, filled in for `host`. */
  function openOther(host = "") {
    store.problem = null;
    if (host !== store.otherHost) store.token = "";
    store.otherHost = host;
    store.otherOpen = true;
  }

  /** Signs in in the browser, or offers an access token when this build cannot. */
  async function signInOn(host: string) {
    const platform = platformOn(host);
    if (!platform?.ready) return openOther(host);
    store.otherOpen = false;
    await connect(host, async () => {
      store.pending = { id: 0, url: "", code: null, host, label: platform.label };
      const begun = await accountsApi.startLogin(host);
      if (!store.pending) {
        void accountsApi.cancelLogin(begun.id);
        throw "login-cancelled: ";
      }
      store.pending = { ...begun, host, label: platform.label };
      void useAppVM().openPage(begun.url);
      return accountsApi.finishLogin(begun.id);
    });
  }

  /** Signs in to a profile's account again. */
  function signInAs(p: Profile) {
    const rule = settings.values.forgeHosts[p.host];
    if (rule) store.otherKind = rule;
    if (kindOf(p.host) === "azure") store.organization = p.login;
    return signInOn(p.host);
  }

  function cancelSignIn() {
    if (store.pending?.url) void accountsApi.cancelLogin(store.pending.id);
    // Not begun yet: `signInOn` stops it as soon as it has.
    else store.pending = null;
  }

  /** What runs on the server typed in: known, or as chosen. */
  const kindOf = (host: string): Software => {
    const known = { github: "github", gitlab: "gitlab", bitbucket: "bitbucket", azure: "azure", codeberg: "gitea", gitea: "gitea" } as const;
    const platform = platformOn(host);
    return platform ? known[platform.id] : store.otherKind;
  };

  /** Signs in on the server typed in, with the access token, or with Git Credential Manager. */
  async function signInOther() {
    const host = store.otherHost.trim().replace(/^https:\/\//i, "").replace(/\/+$/, "").toLowerCase();
    const kind = kindOf(host);
    await connect(host, async () => {
      const viaHelper = !store.token.trim() && helper.value && (kind === "github" || kind === "gitlab");
      const rule = async () => {
        if (!platformOn(host)) await useAppVM().saveHost(host, store.otherKind);
      };
      // The helper is asked by the backend, which has to know what runs there first.
      if (viaHelper) await rule();
      const a = viaHelper ? await accountsApi.addForgeAccount(host, "") : await accountsApi.tokenLogin(host, kind, store.token, store.organization.trim());
      if (!viaHelper) await rule();
      return a;
    });
  }

  /** The page of the server typed in where an access token is made. */
  const tokenPage = computed(() => {
    const host = store.otherHost.trim().replace(/^https:\/\//i, "").replace(/\/+$/, "").toLowerCase();
    if (!/^[a-z0-9.-]+(:\d+)?$/.test(host)) return null;
    return {
      github: `https://${host}/settings/tokens/new?description=Git%20Manager&scopes=repo,workflow,read:org,user:email`,
      gitlab: `https://${host}/-/user_settings/personal_access_tokens?name=Git%20Manager&scopes=api,write_repository`,
      gitea: `https://${host}/user/settings/applications`,
      bitbucket: "https://id.atlassian.com/manage-profile/security/api-tokens",
      azure: /^[\w.-]+$/.test(store.organization.trim()) ? `https://${host}/${store.organization.trim()}/_usersSettings/tokens` : null,
    }[kindOf(host)];
  });
  /** The server typed in is a platform the app knows, so what runs there need not be asked. */
  const otherKnown = computed(() => !!platformOn(store.otherHost));
  /** What runs there, as far as is known now. */
  const otherRuns = computed(() => kindOf(store.otherHost));

  /** Signs in again as the open repository's account. */
  async function signIn() {
    const id = forge.identity;
    const repo = repos.current?.path;
    if (!id || !repo) return;
    if (platformOn(id.host)?.ready || !helper.value) return signInOn(id.host);
    await run(async () => {
      await useForgeVM().signInAgain(repo);
      store.info = t("settings.accounts.signedInAgain", { login: id.login.value ?? "" });
    });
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
    platforms,
    pending,
    arrived,
    landed,
    problem,
    fromSignIn,
    connected,
    identities,
    otherOpen,
    otherHost,
    otherKind,
    otherKnown,
    otherRuns,
    organization,
    token,
    tokenPage,
    helper,
    emailChoices,
    hosts,
    firstAccount,
    inUse,
    isSignedIn,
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
    signInOn,
    signInAs,
    signInOther,
    cancelSignIn,
    endArrival,
    openOther,
    signOut,
    saveIfDirty,
  };
});
