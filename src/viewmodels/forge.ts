// View-model: GitHub and GitLab: who commits, requests and checks, pipelines, releases, avatars and
// author logins. Reads the forge stores first, asks the backend (`@/gateway/forge`) when it has
// to, and writes what comes back into the forge, authors and release-files stores. Views read
// this, never the stores.
import { defineStore } from "pinia";
import { computed, watch } from "vue";
import type { Identity } from "@/gateway/accounts";
import type {
  AttachCheck,
  AttachFiles,
  Checks,
  EditRelease,
  Finding,
  NewRelease,
  Pipeline,
  PrDraft,
  PullRequest,
  Release,
  ReleaseDraft,
  ReleaseFile,
  RunChoices,
  UploadProgress,
} from "@/gateway/forge";
import type { Branch } from "@/gateway/branches";
import { forgeApi, forgeEvents } from "@/gateway/forge";
import { errorText } from "@/format";
import { platformApi } from "@/gateway/platform";
import { t } from "@/i18n";
import { checksOf as branchChecksOf, prOf } from "@/menus/forge";
import { pathIn } from "@/paths";
import { newest } from "@/newest";
import { useAuthorsStore } from "@/stores/authors";
import { useDialogsStore } from "@/stores/dialogs";
import { useFileDropStore } from "@/stores/fileDrop";
import { useForgeStore } from "@/stores/forge";
import { useNoticesStore } from "@/stores/notices";
import { useReleaseFilesStore } from "@/stores/releaseFiles";
import { useRepoStore } from "@/stores/repo";
import { useReposStore } from "@/stores/repos";
import { useSettingsStore } from "@/stores/settings";
import { filterList } from "@/stores/sidebar";
import { useSidebarSectionsStore } from "@/stores/sidebarSections";
import { useTagsStore } from "@/stores/tags";
import { useUiStore } from "@/stores/ui";
import { useAccountsVM } from "./accounts";
import { useAppVM } from "./app";
import { useBranchesVM } from "./branches";
import { useHistoryVM } from "./history";
import { useSyncVM } from "./sync";
import { useRewriteVM } from "./rewrite";
import { formatSize } from "@/cloneOptions";
import type { Step } from "@/progress";
import { useWorkVM } from "./work";
import { withRequestLine } from "@/support";

/** While a check runs, ask again after 20 s, doubling up to 2 minutes. */
const POLL_FIRST = 20_000;
const POLL_MAX = 120_000;

/** How long to wait after scrolling before asking for the logins of the rows in view. */
const AUTHORS_DELAY = 300;

/** The local branch a request from a fork is checked out as (the backend's `fork_branch`). */
export const forkBranch = (pr: PullRequest) => `pr-${pr.number}`;

/** The ref the forge serves a request's head under. */
export function forgeHeadRef(kind: "github" | "gitlab", n: number): string {
  return kind === "gitlab" ? `merge-requests/${n}/head` : `pull/${n}/head`;
}

export const useForgeVM = defineStore("forgeVM", () => {
  const forge = useForgeStore();
  const authors = useAuthorsStore();
  const releaseFiles = useReleaseFilesStore();
  const repo = useRepoStore();
  const repos = useReposStore();
  const notices = useNoticesStore();
  const settings = useSettingsStore();
  const sections = useSidebarSectionsStore();

  /** The open repository's path; empty without one, which the backend refuses. */
  const path = () => repos.current?.path ?? "";

  // ---- state for views -----------------------------------------------------------------------

  const identity = computed(() => forge.identity);
  const status = computed(() => forge.status);
  const loading = computed(() => forge.loading);
  const words = computed(() => forge.words);
  const pushRemote = computed(() => forge.pushRemote);
  const canPublish = computed(() => forge.canPublish);
  const canPush = computed(() => forge.canPush);
  const webLink = (what: "tree" | "commit", name: string) => forge.webLink(what, name);
  const prBases = (branch: string) => forge.prBases(branch);

  /** The sidebar filter has text, so an empty list means no matches. */
  const filtering = computed(() => !!sections.filter.trim());
  /** Requests, pipelines and releases the sidebar filter lets through. */
  const shownRequests = computed(() =>
    filterList(sections.filter, forge.status?.prs ?? [], (p) => `${forge.words.sign}${p.number} ${p.title} ${p.head} ${p.author}`),
  );
  const shownPipelines = computed(() =>
    filterList(sections.filter, forge.status?.pipelines ?? [], (p) => `${p.name} ${p.branch} #${p.number}`),
  );
  const shownReleases = computed(() => filterList(sections.filter, forge.status?.releases ?? [], (r) => `${r.name} ${r.tag}`));

  /** The checked-out branch, which + opens a request for. */
  const requestHead = computed(() => repo.branchInfo?.head ?? null);
  /** Why the checked-out branch cannot get a new request, else null. */
  const requestBlocked = computed(() => {
    const b = requestHead.value;
    if (!b) return t("sidebar.requestNoBranch");
    if (b === repo.branchInfo?.defaultBranch) return t("sidebar.requestOnDefault", { branch: b });
    const pr = forge.status?.prs.find((p) => p.head === b);
    return pr ? t("sidebar.requestExists", { branch: b, sign: forge.words.sign, number: pr.number }) : null;
  });

  /** The request a branch has on the forge, if any. */
  const requestOf = (b: Branch) => prOf(b, repo.branchInfo, forge.status);
  /** The checks of a branch's commit on the forge, if any ran. */
  const checksOfBranch = (b: Branch) => branchChecksOf(b, repo.branchInfo, forge.status);

  // ---- loading and polling -------------------------------------------------------------------

  const token = newest();
  let pollTimer: ReturnType<typeof setTimeout> | undefined;
  let pollDelay = POLL_FIRST;

  /** While a check of a shown branch or a shown pipeline runs, load again later, backing off; stop when none runs. */
  function schedulePoll() {
    clearTimeout(pollTimer);
    const s = forge.status;
    const running =
      s?.checks.some((c) => c.checks.state === "pending") ||
      s?.pipelines?.some((p) => p.state === "running" || p.state === "queued") ||
      s?.releases?.some((r) => r.runs?.some((p) => p.state === "running" || p.state === "queued"));
    if (!running || s?.stale) {
      pollDelay = POLL_FIRST;
      return;
    }
    pollTimer = setTimeout(() => {
      if (document.hasFocus()) void load();
      else schedulePoll();
    }, pollDelay);
    pollDelay = Math.min(pollDelay * 2, POLL_MAX);
  }

  /** Requests and checks; apart from what git says, because it talks to the forge. */
  async function load() {
    const current = repos.current;
    if (!current) return;
    const mine = token.begin();
    forge.loading = true;
    clearTimeout(pollTimer);
    // The last known state from disk, the moment a repository opens.
    if (!forge.status) {
      forgeApi
        .cachedForgeStatus(current.path)
        .then((cached) => {
          if (mine() && !forge.status && cached) forge.status = cached;
        })
        .catch(() => {});
    }
    try {
      const [id, gh] = await Promise.all([useAccountsVM().repoIdentity(current.path), forgeApi.forgeStatus(current.path)]);
      if (!mine()) return;
      forge.identity = id;
      forge.status = gh;
      forge.loadedAt = Date.now();
      // GitHub's default branch outranks init.defaultBranch and the usual names; reload the
      // branches when it decides differently.
      const info = repo.branchInfo;
      if (
        gh.defaultBranch &&
        info &&
        ["init.defaultBranch", "name", ""].includes(info.defaultSource) &&
        gh.defaultBranch !== info.defaultBranch
      ) {
        await useSyncVM().reload("branches", { ask: true });
      }
    } catch (e) {
      if (mine()) notices.fail(e);
    } finally {
      if (mine()) {
        forge.loading = false;
        schedulePoll();
      }
    }
  }

  /** On window focus the forge is asked at most every two minutes; Fetch and Refresh ask right away. */
  function loadIfStale() {
    if (Date.now() - forge.loadedAt > 120_000) void load();
  }

  function reset() {
    token.drop();
    clearTimeout(pollTimer);
    pollDelay = POLL_FIRST;
    forge.loading = false;
    forge.identity = null;
    forge.status = null;
  }

  /** The repository's identity changed (Accounts): show it, and reload for the account it uses. */
  function identityChanged(id: Identity) {
    forge.identity = id;
    void load();
  }

  /** Opens a page of the forge in the browser. */
  function open(url: string) {
    platformApi.openUrl(url).catch((e) => notices.fail(e));
  }

  /** Signs in as the repository's login (the Sign in link under a forge error), then loads again. */
  async function signIn() {
    const repoPath = repos.current?.path;
    if (!repoPath) return;
    await forgeApi.forgeSignIn(repoPath);
    await load();
  }

  /** Signs in again as the repository's account; Git Credential Manager shows its window when it has to. */
  function signInAgain(repoPath: string) {
    return forgeApi.forgeSignInAgain(repoPath);
  }

  // ---- requests ------------------------------------------------------------------------------

  const remote = () => forge.status?.repo?.remote ?? "origin";
  const kind = () => forge.status?.repo?.kind ?? "github";

  /** The checks of a request's head commit. */
  function checksOf(pr: PullRequest): Checks | undefined {
    const c = forge.status?.checks.find((x) => x.sha === pr.headSha)?.checks;
    return c && c.state !== "none" ? c : undefined;
  }

  /** The local branch that has the request's head: its own branch, or `pr-<n>` for a fork. */
  function localBranchOf(pr: PullRequest) {
    const name = pr.fork ? forkBranch(pr) : pr.head;
    return repo.branchInfo?.branches.find((b) => b.kind === "local" && b.branch === name);
  }

  /** The command that fetches a request's head, shown in tooltips. */
  function fetchCommand(pr: PullRequest): string {
    const r = remote();
    return `git fetch ${r} ${forgeHeadRef(kind(), pr.number)}:refs/pull/${r}/${pr.number}`;
  }

  /** Select the request's head in History, fetching it first when the graph does not have it. */
  async function show(pr: PullRequest) {
    const history = useHistoryVM();
    useUiStore().jump("history");
    const inGraph = (hash: string) => !!hash && !!repo.graph?.rows.some((r) => r.hash === hash);
    if (inGraph(pr.headSha)) return history.selectAndReveal(pr.headSha);
    try {
      notices.say(t("forge.fetchingHead", { sign: forge.words.sign, number: pr.number }));
      const sha = await forgeApi.fetchRequestHead(path(), pr.number);
      await useSyncVM().settled();
      notices.dismissNotice();
      if (inGraph(sha)) history.selectAndReveal(sha);
      else notices.fail(t("history.olderThanLoaded", { branch: `${forge.words.sign}${pr.number}` }));
    } catch (e) {
      notices.fail(e);
    }
  }

  /** Switch to the request's branch; one from a fork becomes `pr-<n>`. */
  function checkOut(pr: PullRequest) {
    if (!pr.fork) return useBranchesVM().switchTo(pr.head);
    void useRewriteVM().run((r) => forgeApi.checkOutForkRequest(r, pr.number), t("forge.checkingOut", { branch: forkBranch(pr) }));
  }

  /** What a new request or release says, with the mention of Git Manager when Settings has it on. */
  const supported = (text: string) => (settings.values.supportRequests ? withRequestLine(text) : text);

  /** The title and description Create pull request starts with, from the commits. */
  async function prDraft(branch: string, base: string): Promise<PrDraft> {
    const draft = await forgeApi.prDraft(path(), branch, base);
    return { ...draft, body: supported(draft.body) };
  }

  /** Pushes a branch to its remote (before opening a request for it). */
  function pushBranch(branch: string): Promise<string> {
    return useWorkVM().during("push", () => forgeApi.pushBranch(path(), branch));
  }

  /** Push: shows first where the branch goes and what goes out. `force`: replacing its upstream. */
  function push(branch: string, force = false) {
    useDialogsStore().open("push", { branch, force });
  }

  /** The push dialogs: what goes out, and whether the forge protects the branch it goes to. */
  const pushReceipt = (branch: string, force: boolean) => forgeApi.pushReceipt(path(), branch, force);
  const secretLines = (f: Finding) => forgeApi.secretLines(path(), f);
  const branchProtected = (branch: string, force: boolean) => forgeApi.branchProtected(path(), branch, force);

  /** The push dialog's answer: pushes, then reloads pull requests and checks. */
  function pushNow(branch: string, lease: string | null = null) {
    void useRewriteVM().run(async (r) => {
      const msg = await useWorkVM().during("push", () => forgeApi.pushBranch(r, branch, lease));
      void load();
      return msg;
    });
  }

  /** Opens Create pull request for a branch. */
  function newRequest(branch: string) {
    useDialogsStore().open("createPr", { branch });
  }

  /** Opens the request and asks `reviewers`; says so with its link, then reloads the forge. */
  async function createPr(
    branch: string,
    base: string,
    { title, body, draft, reviewers }: { title: string; body: string; draft: boolean; reviewers: string[] },
    afterCreate: () => void,
  ) {
    const pr = await forgeApi.createPr(path(), branch, base, title, body, draft);
    let unasked = "";
    if (reviewers.length) {
      try {
        await forgeApi.askReviewers(path(), pr.number, reviewers);
      } catch (e) {
        unasked = errorText(e);
      }
    }
    afterCreate();
    notices.clearError();
    notices.say(t("operations.prOpened", { number: pr.number, title: pr.title, ...forge.words }), { url: pr.url });
    if (unasked) notices.fail(t("operations.prNotAsked", { sign: forge.words.sign, number: pr.number, error: unasked }));
    await load();
  }

  // ---- pipelines -----------------------------------------------------------------------------

  /** Runs the failed jobs again, after asking: it uses the forge's runners. */
  async function runAgain(p: Pipeline) {
    const ok = await useDialogsStore().confirm({
      title: t("forge.runAgain.title", { name: p.name, number: p.number }),
      message: t("forge.runAgain.message", { forge: forge.words.forge, branch: p.branch }),
      confirmLabel: t("forge.runAgain.confirm"),
    });
    if (!ok) return;
    try {
      notices.say(await forgeApi.runPipelineAgain(path(), p.id), { url: p.url });
      await load();
    } catch (e) {
      notices.fail(e);
    }
  }

  /** Opens Run pipeline. */
  function openRunPipeline() {
    useDialogsStore().open("runPipeline");
  }

  /** Selects a commit in History, or says it is older than what is loaded (`name` says which). */
  function showCommit(hash: string | null | undefined, name: string) {
    if (hash && repo.graph?.rows.some((r) => r.hash === hash)) useHistoryVM().selectAndReveal(hash);
    else notices.fail(t("history.olderThanLoaded", { branch: name }));
  }

  /** Shows the commit a pipeline ran on. */
  function showPipeline(p: Pipeline) {
    showCommit(p.sha, p.sha.slice(0, 7));
  }

  /** Shows the commit of a release's tag. */
  function showRelease(r: Release) {
    showCommit(useTagsStore().rows.find((x) => x.name === r.tag)?.hash, r.tag);
  }

  /** The workflows and branches Run pipeline offers: from the work tree, no request. */
  function pipelineChoices(): Promise<RunChoices> {
    return forgeApi.pipelineChoices(path());
  }

  /** Starts a pipeline (GitHub: `workflow`; GitLab: null); says what happened and reloads. */
  async function runPipeline(workflow: string | null, branch: string, afterStart: () => void) {
    const done = await forgeApi.runPipeline(path(), workflow, branch);
    afterStart();
    notices.say(done);
    void load();
  }

  /** A pipeline file from a starter (GitHub: a workflow called `name`), said and opened in the IDE. */
  async function createWorkflow(name: string, afterCreate: () => void = () => {}) {
    const repoPath = path();
    const rel = await forgeApi.createWorkflow(repoPath, name);
    afterCreate();
    notices.clearError();
    notices.say(t("dialogs.newWorkflow.created", { file: rel }));
    await useAppVM().openInIde(pathIn(repoPath, rel));
  }

  /** Opens a file of the repository (`.gitlab-ci.yml`) in the IDE. */
  function openFile(file: string) {
    return useAppVM().openInIde(pathIn(path(), file));
  }

  // ---- releases ------------------------------------------------------------------------------

  function newRelease(tag?: string) {
    useDialogsStore().open("release", { tag: tag ?? null });
  }

  /** What New release suggests for a tag: name, notes, whether drafts exist. */
  async function releaseDraft(tag: string): Promise<ReleaseDraft> {
    const draft = await forgeApi.releaseDraft(path(), tag);
    return { ...draft, notes: supported(draft.notes) };
  }

  function createRelease(release: NewRelease): Promise<Release> {
    return forgeApi.createRelease(path(), release);
  }

  /** Publish a draft, after asking: everyone can see it then, and watchers are told. */
  async function publish(r: Release) {
    const ok = await useDialogsStore().confirm({
      title: t("forge.publish.title", { name: r.name }),
      message:
        t("forge.publish.message", { forge: forge.words.forge, tag: r.tag }) +
        (r.files.length ? ` ${t("forge.publish.files", { n: r.files.length }, r.files.length)}` : ""),
      lines: r.files.length ? r.files.map((f) => f.name) : undefined,
      warning: publishWarning(r),
      confirmLabel: t("forge.publish.confirm"),
    });
    if (!ok) return;
    try {
      const done = await forgeApi.publishRelease(path(), r.id);
      notices.say(t("forge.published", { name: done.name }), { url: done.url });
      await load();
    } catch (e) {
      notices.fail(e);
    }
  }

  /** What the publish question warns about: a build of the tag still running or failed, no files. */
  function publishWarning(r: Release): string | undefined {
    const run = r.runs?.[0];
    const facts = run && { name: run.name, number: run.number, tag: r.tag };
    if (facts && (run.state === "running" || run.state === "queued" || run.state === "waiting")) return t("forge.publish.running", facts);
    if (facts && run.state === "failure") return t("forge.publish.failed", facts);
    if (!r.files.length) return t("forge.publish.noFiles");
    return undefined;
  }

  /** Delete a draft, after asking; the tag stays. */
  async function deleteDraft(r: Release) {
    const ok = await useDialogsStore().confirm({
      title: t("forge.deleteDraft.title", { name: r.name }),
      message: t("forge.deleteDraft.message", { tag: r.tag }),
      confirmLabel: t("forge.deleteDraft.confirm"),
      danger: true,
    });
    if (!ok) return;
    try {
      await forgeApi.deleteReleaseDraft(path(), r.id);
      notices.say(t("forge.deletedDraft", { name: r.name }));
      await load();
    } catch (e) {
      notices.fail(e);
    }
  }

  /** Edit a release's title and notes. */
  function editNotes(r: Release) {
    useDialogsStore().open("editRelease", { release: r });
  }

  /** The title and notes a release has on the forge now. */
  function releaseText(r: Release) {
    return forgeApi.releaseText(path(), r.id, r.tag);
  }

  /** Saves a release's title and notes; says so, then reloads the forge. */
  async function saveRelease(edit: EditRelease, afterSave: () => void) {
    const done = await forgeApi.editRelease(path(), edit);
    afterSave();
    notices.say(t("forge.saved", { name: done.name }), { url: done.url });
    await load();
  }

  /** Attach files from this computer to a draft. */
  function attachFiles(r: Release) {
    useDialogsStore().open("attachFiles", { release: r });
  }

  /** Delete one file of a draft, after asking. */
  async function deleteFile(r: Release, f: ReleaseFile) {
    const ok = await useDialogsStore().confirm({
      title: t("forge.deleteFile.title", { file: f.name }),
      message: t("forge.deleteFile.message", { name: r.name }),
      confirmLabel: t("forge.deleteFile.confirm"),
      danger: true,
    });
    if (!ok) return;
    try {
      await forgeApi.deleteReleaseFile(path(), r.id, f.id);
      notices.say(t("forge.deletedFile", { file: f.name }));
      await load();
    } catch (e) {
      notices.fail(e);
    }
  }

  // ---- release files: picking, checking, uploading -------------------------------------------

  /** Lets the user pick files to attach; their paths, or none when cancelled. */
  async function pickReleaseFiles(): Promise<string[]> {
    return (await platformApi.pickFiles(t("dialogs.attachFiles.pick"))) ?? [];
  }

  const drops = useFileDropStore();
  /** Files dropped on the window go to this dialog while it is on top; answers what ends it. */
  const takeDroppedFiles = (dialog: number, add: (paths: string[]) => void) => drops.take(dialog, add);
  /** Files are over the window that this dialog would get. */
  const filesOver = (dialog: number) => drops.over && drops.taker?.dialog === dialog;

  function checkReleaseFiles(tag: string, paths: string[]): Promise<AttachCheck> {
    return forgeApi.checkReleaseFiles(path(), tag, paths);
  }

  function attachReleaseFiles(attach: AttachFiles): Promise<Release> {
    return forgeApi.attachReleaseFiles(path(), attach);
  }

  function cancelReleaseUpload() {
    void forgeApi.cancelReleaseUpload();
  }

  /** Runs `send`, which uploads `files`, with a bar that has a section per file. */
  async function uploading<T>(files: Step[], send: () => Promise<T>): Promise<T> {
    return useWorkVM().during("upload", async (bar) => {
      bar.steps(files);
      const unlisten = await forgeEvents.upload((p: UploadProgress) => {
        bar.step(p.index, files.length);
        bar.within(p.total ? Math.round((100 * p.sent) / p.total) : null);
        bar.detail = t("dialogs.attachFiles.sent", { sent: formatSize(p.sent), total: formatSize(p.total) });
      });
      try {
        return await send();
      } finally {
        unlisten();
      }
    });
  }

  /** Whether a release's files are folded open in the sidebar. */
  const filesOpen = (r: Release) => releaseFiles.isOpen(r);
  const toggleFiles = (r: Release) => releaseFiles.toggle(r);

  // ---- avatars and author logins -------------------------------------------------------------

  /** A GitHub or GitLab profile picture's address, cached on disk by the backend; null without one. */
  function avatar(login: string, host?: string): Promise<string | null> {
    return forgeApi.forgeAvatar(login, host);
  }

  const asked = new Set<string>();
  /** email -> a commit hash by that author, waiting for the next request. */
  const pending = new Map<string, string>();
  let authorsTimer: ReturnType<typeof setTimeout> | undefined;
  const authorsToken = newest();

  watch(
    () => repos.current?.path,
    () => {
      authorsToken.drop();
      authors.logins = {};
      asked.clear();
      pending.clear();
    },
  );

  /** Ask for the authors of these commits soon. */
  function wantAuthors(rows: { hash: string; email: string }[]) {
    if (!settings.values.authorPictures) return;
    for (const r of rows) {
      const email = r.email.toLowerCase();
      if (!email || asked.has(email) || pending.has(email)) continue;
      pending.set(email, r.hash);
    }
    if (pending.size && !authorsTimer) authorsTimer = setTimeout(flushAuthors, AUTHORS_DELAY);
  }

  async function flushAuthors() {
    authorsTimer = undefined;
    const repoPath = repos.current?.path;
    if (!repoPath || !pending.size) return;
    const rows = [...pending].map(([email, hash]) => [hash, email] as [string, string]);
    for (const [email] of pending) asked.add(email);
    pending.clear();
    const mine = authorsToken.still();
    try {
      const found = await forgeApi.authorLogins(repoPath, rows);
      if (mine()) authors.logins = { ...authors.logins, ...found };
    } catch {
      // No pictures: initials stay.
    }
  }

  /** The author's account, for AvatarImg; none (initials) when unknown or pictures are off. */
  function pictureOf(email: string): { login: string | null; host?: string } {
    const author = settings.values.authorPictures ? authors.logins[email.toLowerCase()] : undefined;
    return author ?? { login: null };
  }

  return {
    identity,
    status,
    loading,
    words,
    pushRemote,
    canPublish,
    canPush,
    webLink,
    prBases,
    filtering,
    shownRequests,
    shownPipelines,
    shownReleases,
    requestHead,
    requestBlocked,
    requestOf,
    checksOfBranch,
    newRequest,
    openRunPipeline,
    showPipeline,
    showRelease,
    load,
    loadIfStale,
    reset,
    identityChanged,
    open,
    signIn,
    signInAgain,
    checksOf,
    localBranchOf,
    fetchCommand,
    show,
    checkOut,
    prDraft,
    pushBranch,
    push,
    pushReceipt,
    secretLines,
    branchProtected,
    pushNow,
    createPr,
    runAgain,
    pipelineChoices,
    runPipeline,
    createWorkflow,
    openFile,
    newRelease,
    releaseDraft,
    createRelease,
    publish,
    deleteDraft,
    editNotes,
    releaseText,
    saveRelease,
    attachFiles,
    deleteFile,
    pickReleaseFiles,
    takeDroppedFiles,
    filesOver,
    checkReleaseFiles,
    attachReleaseFiles,
    cancelReleaseUpload,
    uploading,
    filesOpen,
    toggleFiles,
    avatar,
    wantAuthors,
    pictureOf,
  };
});
