// View-model: the app: settings and the Settings view, IDEs, updates, the git log, feedback and
// crash reports, the window's theme and zoom. Reads the settings, settingsForm, updates, gitLog
// and feedback stores first, asks the backend (`@/gateway/app`) when it has to, and writes what
// comes back into them. Views read this, never the stores.
//
// Besides its own commands it has four parts, each read as `useAppVM().form`, `.updates`,
// `.gitLog` and `.feedback`, so the views that use one part keep their names.
import { defineStore, storeToRefs } from "pinia";
import { computed, reactive, ref, watch } from "vue";
import type { RecentError, ReportKind } from "@/feedback";
import { errorText } from "@/format";
import type { BranchLayout, DisplayChoice, GitCall, HostKind, IdeChoice, LayoutKind, Period, RepoBranching, Settings, SystemDisplay, Tool } from "@/gateway/app";
import { appApi } from "@/gateway/app";
import { platformApi } from "@/gateway/platform";
import { t } from "@/i18n";
import { branchingFor, periodName, preset, resolveRoles, withBranching, withPeriod } from "@/layout";
import { pathIn } from "@/paths";
import { writeStored } from "@/persisted";
import { useDialogsStore } from "@/stores/dialogs";
import { useFeedbackStore } from "@/stores/feedback";
import { callKey, samePath, useGitLogStore } from "@/stores/gitLog";
import { useNoticesStore } from "@/stores/notices";
import { useRepoStore } from "@/stores/repo";
import { useReposStore } from "@/stores/repos";
import { useSettingsStore } from "@/stores/settings";
import {
  nameExamples,
  patched as patchedWith,
  repoKeyIn,
  savedValues as savedValuesOf,
  useSettingsFormStore,
  validArchiveDays,
  validDays,
  validFetchMinutes,
  validPattern,
  validSprintDays,
  validWords,
} from "@/stores/settingsForm";
import type { Drafts } from "@/stores/settingsForm";
import type { Offer } from "@/stores/updates";
import { useUpdatesStore } from "@/stores/updates";
import { useUiStore } from "@/stores/ui";
import { followsSystem, showDisplay, shownDisplay, storedDisplay, USUAL } from "@/display";
import { setSounds } from "@/chime";
import { followTheme, setPalette, setTheme } from "@/theme";
import { ZOOM_KEY, stepZoom, validZoom, zoomCodec } from "@/zoom";
import { useAccountsVM } from "./accounts";
import { useBranchesVM } from "./branches";

/** How many errors of this session a report can include. */
const KEEP_ERRORS = 20;
/** How often the running app looks for updates again. */
const UPDATES_EVERY = 6 * 3600 * 1000;

export const useAppVM = defineStore("appVM", () => {
  const notices = useNoticesStore();
  const settings = useSettingsStore();
  const repos = useReposStore();
  const repo = useRepoStore();
  const ui = useUiStore();

  // ── Opening things ──

  // Each takes the full path of a file or folder. Other view-models wrap these for what they have
  // (a worktree, a file of the repository).

  /** Opens a repository or worktree folder, or a file in one at a line, in the IDE chosen for it. */
  async function openInIde(path: string, line?: number) {
    try {
      await appApi.openInIde(path, line);
    } catch (e) {
      notices.fail(e);
    }
  }

  /** Opens a terminal in a folder, or in the folder a file is in. */
  async function openInTerminal(path: string) {
    try {
      await appApi.openInTerminal(path);
    } catch (e) {
      notices.fail(e);
    }
  }

  /** Shows a folder in the file manager, or a file selected in its folder. */
  async function openFolder(path: string) {
    try {
      await appApi.openFolder(path);
    } catch (e) {
      notices.fail(e);
    }
  }

  /** Opens a file in the application the system has for it; one that could start something is only shown in its folder. */
  async function openFile(path: string) {
    try {
      if (!(await appApi.openFile(path))) notices.say(t("menus.openIn.runs"));
    } catch (e) {
      notices.fail(e);
    }
  }

  /** Opens the open repository (and a file in it, at a line) in the chosen IDE. */
  function openRepoInIde(file?: string, line?: number) {
    const current = repos.current;
    if (current) return openInIde(file ? pathIn(current.path, file) : current.path, line);
  }

  /** Copies text to the clipboard and says so (`what` names it). */
  async function copyText(text: string, what: string) {
    try {
      await navigator.clipboard.writeText(text);
      notices.say(t("operations.copied", { what }));
    } catch (e) {
      notices.fail(e);
    }
  }

  /** Opens a web page in the default browser. */
  async function openPage(url: string) {
    try {
      await platformApi.openUrl(url);
    } catch (e) {
      notices.fail(e);
    }
  }

  /** Lets the user pick a folder, starting in `start`; null when cancelled. */
  const pickFolder = (title: string, start?: string) => platformApi.pickFolder(title, start);

  // ── Settings ──

  const values = computed(() => settings.values);
  const staleDays = computed(() => settings.staleDays);
  const ideName = computed(() => settings.ideName);
  const zoomed = computed(() => settings.zoomed);

  /** Throws, so the caller can report it together with the repository list. */
  async function loadSettings() {
    const [saved] = await Promise.all([appApi.getSettings(), readSystem()]);
    settings.values = saved;
    loaded.value = true;
  }

  /** The page's look follows the settings once they are there; until then it is as it was last. */
  const loaded = ref(false);
  const prefersContrast = window.matchMedia?.("(prefers-contrast: more), (forced-colors: active)");
  /** Reads the system's accessibility settings; the web view tells about contrast by itself. */
  async function readSystem() {
    const none: SystemDisplay = { colorVision: null, laneShapes: null, highContrast: null, textScale: null };
    const system = await appApi.systemDisplay().catch(() => none);
    settings.system = { ...system, highContrast: system.highContrast || !!prefersContrast?.matches };
  }
  prefersContrast?.addEventListener("change", () => void readSystem());
  // They are changed in another window, so look again on the way back.
  window.addEventListener("focus", () => loaded.value && void readSystem());

  /** Colours, shapes, contrast and text size as shown: picked here, or the system's. */
  const look = computed(() => (loaded.value ? shownDisplay(settings.values, settings.system) : storedDisplay()));
  const fromSystem = (choice: DisplayChoice) => followsSystem(choice, settings.values.ownDisplay, settings.system);
  const pickedHere = (choice: DisplayChoice) => settings.values.ownDisplay.includes(choice);

  /** Picks some of the look by hand; it no longer follows the system. */
  function pickLook(patch: Partial<Pick<Settings, DisplayChoice>>) {
    update({ ...patch, ownDisplay: [...new Set([...settings.values.ownDisplay, ...(Object.keys(patch) as DisplayChoice[])])] });
  }

  /** Lets go of what was picked by hand: as the system has it, or the usual. */
  function resetLook(choice: DisplayChoice) {
    update({ [choice]: USUAL[choice], ownDisplay: settings.values.ownDisplay.filter((c) => c !== choice) });
  }

  async function saveSettings(next: Settings) {
    try {
      settings.values = await appApi.saveSettings(next);
      void loadIdeName();
    } catch (e) {
      notices.fail(e);
    }
  }

  /** Remembers what runs on a server that was signed in to (Settings, General, Your own servers). */
  const saveHost = (host: string, kind: HostKind) =>
    saveSettings({ ...settings.values, forgeHosts: { ...settings.values.forgeHosts, [host]: kind } });

  /** Ctrl+= and Ctrl+- (dir), or back to 100 % (0): shown at once, then saved. */
  function zoom(dir: -1 | 0 | 1) {
    settings.zoomed++;
    const next = dir === 0 ? 1 : stepZoom(settings.values.zoom, dir);
    if (next === settings.values.zoom) return;
    settings.values = { ...settings.values, zoom: next };
    void saveSettings(settings.values);
  }

  /** The name of the IDE the open repository opens in, for every "Open in ..." button. */
  async function loadIdeName() {
    const current = repos.current;
    if (!current) return;
    try {
      const r = await appApi.resolveIde(current.path);
      if (repos.current?.path === current.path) settings.ideName = r.choice?.name ?? t("settings.ideFallback");
    } catch {
      settings.ideName = t("settings.ideFallback");
    }
  }

  // The page follows the theme and palette; the native window follows the page.
  watch(() => settings.values.theme, setTheme);
  watch(() => settings.values.palette, setPalette);
  watch(look, showDisplay, { immediate: true });
  watch(() => settings.values.sounds, setSounds, { immediate: true });
  followTheme(({ pref, background, text }) => {
    // Outside Tauri, or on a system without these, the window keeps its own colors.
    appApi.setTitleBarColor(background, text).catch(() => undefined);
    platformApi.setWindowTheme(pref === "system" ? null : pref).catch(() => undefined);
  });

  // The whole window zooms, also before the settings have loaded (the level is kept locally too).
  let zoomedTo = 1;
  watch(
    () => settings.values.zoom,
    (level) => {
      const next = validZoom(level);
      if (next === zoomedTo) return;
      zoomedTo = next;
      writeStored(ZOOM_KEY, next, zoomCodec);
      platformApi.setZoom(next).catch(() => undefined);
    },
    { immediate: true },
  );

  // ── Settings view ──

  const formStore = useSettingsFormStore();
  const { message, drafts, ides, scanning, testing, previewNames, about } = storeToRefs(formStore);
  const repoPath = computed(() => repos.current?.path ?? "");
  const repoName = computed(() => repos.current?.name ?? "");
  const saved = computed(() => settings.values);
  const savedValues = (s: Settings) => savedValuesOf(s, repoPath.value);
  const patched = () => patchedWith(saved.value, drafts.value, repoPath.value);

  watch(
    () => ui.settingsSection,
    () => (message.value = null),
  );

  /** Settings opened: drafts start from what is saved. */
  function startForm() {
    drafts.value = savedValues(saved.value);
    message.value = null;
    previewNow();
  }

  // After a save, refresh only the drafts that were not being edited.
  watch(saved, (now, old) => {
    const before = savedValues(old);
    const after = savedValues(now);
    const d = { ...drafts.value };
    for (const k of Object.keys(d) as (keyof Drafts)[]) if (d[k] === before[k]) (d as Record<string, unknown>)[k] = after[k];
    drafts.value = d;
  });

  const dirtyFields = computed(() => {
    const s = savedValues(saved.value);
    return (Object.keys(s) as (keyof Drafts)[]).filter((k) => drafts.value[k] !== s[k]);
  });

  /** Where unsaved edits are, as shown when closing is tried. */
  const dirtyWhere = computed(() => {
    const f = dirtyFields.value;
    const out: string[] = [];
    if (f.includes("staleDays")) out.push(t("settings.unsaved.stale"));
    if (f.includes("fetchMinutes")) out.push(t("settings.unsaved.fetch"));
    if (f.includes("archiveDays")) out.push(t("settings.unsaved.archive"));
    if (f.some((k) => k.startsWith("global"))) out.push(t("settings.unsaved.globalIde"));
    if (f.some((k) => k.startsWith("repo"))) out.push(t("settings.unsaved.repoIde", { repo: repoName.value }));
    if (f.some((k) => k === "pattern" || k === "words")) out.push(t("settings.unsaved.names", { repo: repoName.value }));
    if (f.some((k) => ["testing", "production", "sprintDays", "sprintStart"].includes(k)))
      out.push(t("settings.unsaved.layout", { repo: repoName.value }));
    if (useAccountsVM().dirty) out.push(t("settings.unsaved.profile"));
    return out;
  });
  watch(
    () => dirtyWhere.value.length > 0,
    (d) => ui.setSettingsDirty(d),
  );

  /** Saves a choice, together with every valid draft. */
  function update(patch: Partial<Settings>) {
    void saveSettings({ ...patched(), ...patch });
  }

  /** Saves the drafts; numbers out of range go back to what is saved. */
  function commitDrafts() {
    const d = drafts.value;
    const s = savedValues(saved.value);
    if (!validDays(d.staleDays)) drafts.value = { ...drafts.value, staleDays: saved.value.staleDays };
    if (!validFetchMinutes(d.fetchMinutes)) drafts.value = { ...drafts.value, fetchMinutes: saved.value.fetchMinutes };
    if (!validArchiveDays(d.archiveDays)) drafts.value = { ...drafts.value, archiveDays: saved.value.archiveDays };
    if (!validWords(d.words)) drafts.value = { ...drafts.value, words: s.words };
    if (!validSprintDays(d.sprintDays)) drafts.value = { ...drafts.value, sprintDays: s.sprintDays };
    // An invalid pattern stays as typed, with its hint, until it is fixed.
    if (dirtyFields.value.length) void saveSettings(patched());
  }

  async function saveAndLeave() {
    commitDrafts();
    if (!(await useAccountsVM().saveIfDirty())) {
      ui.settingsSection = "accounts";
      return;
    }
    ui.leaveSettings();
  }

  function discardAndLeave() {
    drafts.value = savedValues(saved.value);
    useAccountsVM().edit(null);
    ui.leaveSettings();
  }

  async function scan(rescan: boolean) {
    scanning.value = true;
    try {
      ides.value = await appApi.detectIdes(rescan);
    } catch (e) {
      message.value = { text: errorText(e), error: true };
    } finally {
      scanning.value = false;
    }
  }

  function choiceFor(value: string, command: string | null): IdeChoice | null {
    if (!value) return null;
    if (value === "custom") return { id: "custom", name: t("settings.ide.customName"), path: null, command: command ?? "" };
    const ide = ides.value.find((i) => i.id === value);
    return ide ? { id: ide.id, name: ide.name, path: ide.path, command: null } : null;
  }

  const repoKey = computed(() => repoKeyIn(saved.value, repoPath.value));
  const repoChoice = computed(() => saved.value.repoIde[repoKey.value] ?? null);

  const fallbackName = computed(() => {
    const ws = ides.value.find((i) => i.id === "webstorm") ?? ides.value[0];
    return ws ? ws.name : t("settings.ide.noneFound");
  });

  function setGlobalIde(value: string) {
    update({ ide: choiceFor(value, saved.value.ide?.command ?? null) });
  }

  function setRepoIde(value: string) {
    const map = { ...patched().repoIde };
    const c = choiceFor(value, repoChoice.value?.command ?? null);
    if (c) map[repoKey.value] = c;
    else delete map[repoKey.value];
    update({ repoIde: map });
  }

  /** The choice that applies to this repo right now (what "Open in ..." uses). */
  const effective = computed<IdeChoice | null>(
    () =>
      repoChoice.value ??
      saved.value.ide ??
      choiceFor(ides.value.find((i) => i.id === "webstorm")?.id ?? ides.value[0]?.id ?? "", null),
  );

  /** Opens the repository with the IDE that applies, to check it works. */
  async function testIde() {
    const c = effective.value;
    if (!c) return;
    testing.value = true;
    message.value = null;
    try {
      await appApi.testIde(repoPath.value, c);
      message.value = { text: t("settings.ide.tested", { repo: repoName.value, ide: c.name }), error: false };
    } catch (e) {
      message.value = { text: errorText(e), error: true };
    } finally {
      testing.value = false;
    }
  }

  /** A chosen IDE that is no longer where it was found. */
  const missing = (c: IdeChoice | null) => !!c && c.id !== "custom" && !ides.value.some((i) => i.path === c.path);

  const branching = computed(() => branchingFor(saved.value, repoPath.value));
  const localBranches = computed(() => repo.branchInfo?.branches.filter((b) => b.kind === "local").map((b) => b.branch) ?? []);

  function saveBranching(patch: Partial<RepoBranching>) {
    void saveSettings(withBranching(patched(), repoPath.value, { ...branchingFor(patched(), repoPath.value), ...patch }));
  }

  function saveLayout(patch: Partial<BranchLayout>) {
    const b = branchingFor(patched(), repoPath.value);
    saveBranching({ layout: { ...b.layout, ...patch } });
  }

  function chooseKind(kind: LayoutKind) {
    const b = branchingFor(patched(), repoPath.value);
    saveBranching({ layout: preset(kind, b.layout) });
  }

  function setPeriod(p: Period) {
    const b = branchingFor(patched(), repoPath.value);
    saveBranching({ layout: withPeriod(b.layout, p) });
  }

  // Branch names the pattern makes from the example messages, a moment after typing stops.
  let previewTimer: ReturnType<typeof setTimeout> | undefined;
  function previewNow(delay = 0) {
    const { pattern, words } = drafts.value;
    clearTimeout(previewTimer);
    if (!validPattern(pattern) || !validWords(words)) return;
    previewTimer = setTimeout(async () => {
      previewNames.value = await useBranchesVM()
        .branchNamePreview(pattern, Math.round(words), nameExamples())
        .catch(() => []);
    }, delay);
  }
  // Keyed as text, so replacing the drafts after a save does not ask again for the same names.
  watch(
    () => `${drafts.value.pattern}\u0000${drafts.value.words}`,
    () => previewNow(150),
  );

  const roles = computed(() => (repo.branchInfo ? resolveRoles(branching.value, repo.branchInfo) : null));
  const protectedList = computed(() => [...(roles.value?.protected ?? [])].join(", "));

  /** Today's branch name for each period, as option labels. */
  const periodExamples = computed(() => {
    const l = branching.value.layout;
    const today = new Date();
    return { day: periodName("day", l, today), week: periodName("week", l, today), sprint: periodName("sprint", l, today) };
  });

  async function loadAbout() {
    try {
      about.value = await appApi.aboutInfo();
    } catch {
      /* About is informational only. */
    }
  }

  const form = reactive({
    repoName,
    message,
    drafts,
    dirtyWhere,
    start: startForm,
    update,
    commitDrafts,
    saveAndLeave,
    discardAndLeave,
    ides,
    scanning,
    testing,
    scan,
    repoChoice,
    fallbackName,
    setGlobalIde,
    setRepoIde,
    effective,
    testIde,
    missing,
    branching,
    localBranches,
    saveBranching,
    saveLayout,
    chooseKind,
    setPeriod,
    previewNames,
    roles,
    protectedList,
    periodExamples,
    about,
    loadAbout,
  });

  // ── Updates ──

  const updatesStore = useUpdatesStore();
  const up = storeToRefs(updatesStore);

  async function check(force = false) {
    if (up.checking.value) return;
    up.checking.value = true;
    try {
      up.status.value = await appApi.updateStatus(settings.values.checkUpdates, force);
      if (force) {
        up.message.value = up.offers.value.length ? null : { text: t("settings.updates.allCurrent"), error: false };
        if (up.status.value.app.error) up.message.value = { text: up.status.value.app.error, error: true };
      }
    } catch (e) {
      up.message.value = { text: errorText(e), error: true };
    } finally {
      up.checking.value = false;
    }
  }

  async function install(id: Tool["id"]) {
    if (up.installing.value) return;
    up.installing.value = id;
    up.message.value = null;
    try {
      up.message.value = { text: await appApi.installTool(id), error: false };
      up.failed.value = null;
    } catch (e) {
      up.message.value = { text: errorText(e), error: true };
      up.failed.value = id;
    } finally {
      up.installing.value = null;
    }
    await check();
  }

  /** "Not now" on these offers: not offered again until a newer version. */
  function dismiss(list: Offer[]) {
    up.dismissed.value = [...new Set([...up.dismissed.value, ...list.map((o) => o.key)])].slice(-50);
  }

  // Another channel, or checks turned on or off: look again with it.
  watch(
    () => [settings.values.releaseChannel, settings.values.checkUpdates],
    () => {
      if (up.status.value) void check(true);
    },
  );

  let updatesTimer: ReturnType<typeof setInterval> | undefined;

  /**
   * On start (settings loaded, repository open): look, offer what was found in the setup dialog,
   * and keep looking every few hours, then with a notice. Only what the user needs is brought up
   * unasked, once per version: a missing tool and a new Git Manager. Newer git and Git Credential
   * Manager wait in Settings › Updates.
   */
  async function startUpdates() {
    await check();
    if (up.unasked.value.length && (settings.values.askAtStartup || up.noGit.value)) useDialogsStore().open("setup");
    clearInterval(updatesTimer);
    updatesTimer = setInterval(async () => {
      if (!settings.values.checkUpdates) return;
      const before = new Set(up.unasked.value.map((o) => o.key));
      await check();
      const fresh = up.unasked.value.filter((o) => !before.has(o.key));
      if (fresh.length)
        notices.say(t("settings.updates.found"), {
          action: { label: t("settings.updates.show"), run: () => ui.openSettings("updates") },
        });
    }, UPDATES_EVERY);
  }

  const updates = reactive({
    status: up.status,
    checking: up.checking,
    installing: up.installing,
    message: up.message,
    failed: up.failed,
    tools: up.tools,
    git: up.git,
    noGit: up.noGit,
    offers: up.offers,
    pending: up.pending,
    unasked: up.unasked,
    check,
    install,
    dismiss,
    start: startUpdates,
  });

  // ── Git log ──

  const logStore = useGitLogStore();
  const lg = storeToRefs(logStore);

  /** Read the list again; `quiet` keeps a failure out of the error bar (the error bar calls it). */
  async function loadLog(quiet = false) {
    try {
      // The backend appends calls as they finish; the view orders them by when they started.
      lg.calls.value = (await appApi.gitLog()).sort((a, b) => a.startedMs - b.startedMs);
    } catch (e) {
      if (!quiet) notices.fail(e);
    }
  }

  /** Newest first, after the filters. */
  const shownCalls = computed(() => {
    const here = repos.current?.path;
    const q = lg.query.value.trim().toLowerCase();
    return lg.calls.value
      .filter((c) => !lg.thisRepo.value || !here || samePath(c.repo, here))
      .filter((c) => !lg.changesOnly.value || c.changes || c.exitCode !== 0)
      .filter((c) => !q || c.args.toLowerCase().includes(q) || c.output.toLowerCase().includes(q))
      .reverse();
  });

  function toggleCall(c: GitCall) {
    const k = callKey(c);
    const next = new Set(lg.open.value);
    if (!next.delete(k)) next.add(k);
    lg.open.value = next;
  }

  /**
   * The git command behind an error shown at `at` (ms): the last command that changes something
   * and failed, ending within a few seconds before it. Reads are left out, since many of them fail
   * on purpose (`config --get` of an unset key); errors the app raises itself have none.
   */
  function failureAt(at: number): GitCall | null {
    const here = repos.current?.path;
    const calls = lg.calls.value;
    for (let i = calls.length - 1; i >= 0; i--) {
      const c = calls[i];
      const end = c.startedMs + c.durationMs;
      if (end > at + 1_000) continue;
      if (end < at - 5_000) return null;
      if (c.exitCode !== 0 && c.changes && (!here || samePath(c.repo, here))) return c;
    }
    return null;
  }

  /** Open the log on one call, unfolded, with the filters cleared so it shows. */
  function showCall(c: GitCall) {
    lg.query.value = "";
    const here = repos.current?.path;
    if (here && !samePath(c.repo, here)) lg.thisRepo.value = false;
    if (!c.changes) lg.changesOnly.value = false;
    lg.focused.value = callKey(c);
    lg.open.value = new Set([...lg.open.value, callKey(c)]);
    ui.jump("log");
  }

  /** The folder the backend writes its log files to, in the file manager. */
  async function openLogFolder() {
    try {
      await appApi.openLogFolder();
    } catch (e) {
      notices.fail(e);
    }
  }

  const gitLog = reactive({
    calls: lg.calls,
    thisRepo: lg.thisRepo,
    changesOnly: lg.changesOnly,
    query: lg.query,
    open: lg.open,
    focused: lg.focused,
    shown: shownCalls,
    load: loadLog,
    toggle: toggleCall,
    failureAt,
    showCall,
    openFolder: openLogFolder,
  });

  // ── Feedback and crash reports ──

  const feedbackStore = useFeedbackStore();
  /** Messages already offered for a report this session, so one error asks once. */
  const offered = new Set<string>();

  function openFeedback(kind: ReportKind = "bug") {
    useDialogsStore().open("feedback", { report: kind });
  }

  /** Remember an error; an uncaught one also offers a report (once per message). */
  function recordError(text: string, source: RecentError["source"]) {
    feedbackStore.errors = [...feedbackStore.errors, { at: Date.now(), message: text, source }].slice(-KEEP_ERRORS);
    if (source !== "uncaught" || !settings.values.offerReports || offered.has(text)) return;
    offered.add(text);
    notices.say(t("dialogs.feedback.offerError"), {
      bad: true,
      action: { label: t("dialogs.feedback.offerAction"), run: () => openFeedback("bug") },
    });
  }

  /** Uncaught errors and rejected promises go to the log file, and can be reported. */
  function logUncaught(text: string) {
    void appApi.logFrontend("error", text);
    recordError(text, "uncaught");
  }

  // Every error the user sees also goes to the log file.
  watch(
    () => notices.failures,
    () => {
      if (!notices.error) return;
      void appApi.logFrontend("error", notices.error);
      recordError(notices.error, "shown");
    },
    { flush: "sync" },
  );

  /** At start, after the settings: take the crash files and offer to report them. */
  async function checkCrashes() {
    try {
      feedbackStore.crashes = await appApi.takeCrashReports();
    } catch {
      return;
    }
    if (!feedbackStore.crashes.length || !settings.values.offerReports) return;
    notices.say(t("dialogs.feedback.offerCrash", feedbackStore.crashes.length), {
      bad: true,
      action: { label: t("dialogs.feedback.offerAction"), run: () => openFeedback("crash") },
    });
  }

  const feedback = reactive({
    errors: computed(() => feedbackStore.errors),
    crashes: computed(() => feedbackStore.crashes),
    open: openFeedback,
    recordError,
    logUncaught,
    checkCrashes,
    /** Versions, the OS and the end of the log (`logLines` lines) for a report. */
    context: (logLines: number) => appApi.reportContext(logLines),
    /** Files the report as a GitHub issue with this login. */
    send: (login: string, title: string, body: string) => appApi.sendFeedback(login, title, body),
    /** Opens the prefilled issue page; throws when the browser cannot be opened. */
    openIssuePage: (url: string) => platformApi.openUrl(url),
  });

  return {
    openInIde,
    openFile,
    openInTerminal,
    openFolder,
    openRepoInIde,
    copyText,
    saveHost,
    openPage,
    pickFolder,
    values,
    staleDays,
    ideName,
    zoomed,
    loadSettings,
    look,
    fromSystem,
    pickedHere,
    pickLook,
    resetLook,
    saveSettings,
    zoom,
    loadIdeName,
    form,
    updates,
    gitLog,
    feedback,
  };
});
