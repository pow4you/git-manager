import { defineStore } from "pinia";
import { computed, ref, watch } from "vue";
import type { AboutInfo, BranchLayout, Ide, IdeChoice, LayoutKind, Period, RepoBranching, Settings } from "@/api";
import { api, errorText } from "@/api";
import { t } from "@/i18n";
import { branchingFor, periodName, preset, resolveRoles, withBranching, withPeriod } from "@/layout";
import { useAccountsVM } from "@/viewmodels/accounts";
import { useRepoStore } from "./repo";
import { useReposStore } from "./repos";
import { useSettingsStore } from "./settings";
import { useUiStore } from "./ui";

/** Text fields of Settings, edited as drafts and saved on Enter or when the field loses focus. */
export type Drafts = {
  staleDays: number;
  fetchMinutes: number;
  archiveDays: number;
  globalName: string;
  globalCommand: string;
  repoName: string;
  repoCommand: string;
  pattern: string;
  words: number;
  testing: string;
  production: string;
  sprintDays: number;
  sprintStart: string;
};

export const validDays = (d: number) => Number.isFinite(d) && Math.round(d) >= 1 && Math.round(d) <= 3650;
/** 0 turns automatic fetching off; at most once a day. */
export const validFetchMinutes = (m: number) => Number.isFinite(m) && Math.round(m) >= 0 && Math.round(m) <= 1440;
/** 0 keeps archived things until deleted by hand. */
export const validArchiveDays = (d: number) => Number.isFinite(d) && Math.round(d) >= 0 && Math.round(d) <= 3650;
export const validPattern = (p: string) => !p.trim() || (p.includes("{name}") && !/\s/.test(p.trim()));
export const validWords = (w: number) => Number.isFinite(w) && Math.round(w) >= 1 && Math.round(w) <= 8;
/** 4 words is the default, stored as 0 so a later default change reaches it. */
const storedWords = (w: number) => (Math.round(w) === 4 ? 0 : Math.round(w));
const validSprintDays = (d: number) => Number.isFinite(d) && Math.round(d) >= 0 && Math.round(d) <= 90;

/** Commit messages the name pattern is shown with. */
/** Example commit messages the branch-name preview names. */
export const nameExamples = () => [
  t("settings.branches.exampleMessages.first"),
  t("settings.branches.exampleMessages.second"),
  t("settings.branches.exampleMessages.third"),
];

/**
 * The Settings view: drafts of its text fields, what is unsaved, and saving. Choices (selects,
 * checkboxes) save at once, together with every valid draft. Also the IDEs found on this computer,
 * and About.
 */
export const useSettingsFormStore = defineStore("settingsForm", () => {
  const profiles = useAccountsVM();
  const repo = useRepoStore();
  const repos = useReposStore();
  const settings = useSettingsStore();
  const ui = useUiStore();

  const repoPath = computed(() => repos.current?.path ?? "");
  const repoName = computed(() => repos.current?.name ?? "");
  const saved = computed(() => settings.values);

  /** A message about the last test or scan, cleared when the section changes. */
  const message = ref<{ text: string; error: boolean } | null>(null);
  watch(
    () => ui.settingsSection,
    () => (message.value = null),
  );

  // ----- Drafts -----

  function repoKeyIn(s: Settings) {
    return Object.keys(s.repoIde).find((k) => k.toLowerCase() === repoPath.value.toLowerCase()) ?? repoPath.value;
  }

  function savedValues(s: Settings): Drafts {
    const own = s.repoIde[repoKeyIn(s)];
    const b = branchingFor(s, repoPath.value);
    return {
      pattern: b.pattern,
      words: b.words || 4,
      testing: b.layout.testing,
      production: b.layout.production,
      sprintDays: b.layout.sprintDays,
      sprintStart: b.layout.sprintStart,
      staleDays: s.staleDays,
      fetchMinutes: s.fetchMinutes,
      archiveDays: s.archiveDays,
      globalName: s.ide?.id === "custom" ? s.ide.name : "",
      globalCommand: s.ide?.id === "custom" ? (s.ide.command ?? "") : "",
      repoName: own?.id === "custom" ? own.name : "",
      repoCommand: own?.id === "custom" ? (own.command ?? "") : "",
    };
  }

  const drafts = ref<Drafts>(savedValues(saved.value));

  /** Settings opened: drafts start from what is saved. */
  function start() {
    drafts.value = savedValues(saved.value);
    message.value = null;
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
    if (profiles.dirty) out.push(t("settings.unsaved.profile"));
    return out;
  });
  watch(
    () => dirtyWhere.value.length > 0,
    (d) => ui.setSettingsDirty(d),
  );

  /** Saved settings with every valid draft applied. */
  function patched(): Settings {
    const s = saved.value;
    const d = drafts.value;
    const next: Settings = { ...s, repoIde: { ...s.repoIde } };
    if (validDays(d.staleDays)) next.staleDays = Math.round(d.staleDays);
    if (validFetchMinutes(d.fetchMinutes)) next.fetchMinutes = Math.round(d.fetchMinutes);
    if (validArchiveDays(d.archiveDays)) next.archiveDays = Math.round(d.archiveDays);
    if (s.ide?.id === "custom")
      next.ide = { ...s.ide, name: d.globalName.trim() || t("settings.ide.customName"), command: d.globalCommand };
    const own = s.repoIde[repoKey.value];
    if (own?.id === "custom")
      next.repoIde[repoKey.value] = { ...own, name: d.repoName.trim() || t("settings.ide.customName"), command: d.repoCommand };
    const b = branchingFor(s, repoPath.value);
    const layout: BranchLayout = {
      ...b.layout,
      testing: d.testing.trim(),
      production: d.production.trim(),
      sprintDays: validSprintDays(d.sprintDays) ? Math.round(d.sprintDays) : b.layout.sprintDays,
      sprintStart: d.sprintStart,
    };
    const nb: RepoBranching = {
      ...b,
      pattern: validPattern(d.pattern) ? d.pattern.trim() : b.pattern,
      words: validWords(d.words) ? storedWords(d.words) : b.words,
      layout,
    };
    return JSON.stringify(nb) === JSON.stringify(b) ? next : withBranching(next, repoPath.value, nb);
  }

  /** Saves a choice, together with every valid draft. */
  function update(patch: Partial<Settings>) {
    void settings.save({ ...patched(), ...patch });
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
    if (dirtyFields.value.length) void settings.save(patched());
  }

  async function saveAndLeave() {
    commitDrafts();
    if (!(await profiles.saveIfDirty())) {
      ui.settingsSection = "accounts";
      return;
    }
    ui.leaveSettings();
  }

  function discardAndLeave() {
    drafts.value = savedValues(saved.value);
    profiles.edit(null);
    ui.leaveSettings();
  }

  // ----- IDE -----

  const ides = ref<Ide[]>([]);
  const scanning = ref(false);
  const testing = ref(false);

  async function scan(rescan: boolean) {
    scanning.value = true;
    try {
      ides.value = await api.detectIdes(rescan);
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

  const repoKey = computed(() => repoKeyIn(saved.value));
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
      await api.testIde(repoPath.value, c);
      message.value = { text: t("settings.ide.tested", { repo: repoName.value, ide: c.name }), error: false };
    } catch (e) {
      message.value = { text: errorText(e), error: true };
    } finally {
      testing.value = false;
    }
  }

  /** A chosen IDE that is no longer where it was found. */
  const missing = (c: IdeChoice | null) => !!c && c.id !== "custom" && !ides.value.some((i) => i.path === c.path);

  // ----- Branches -----

  const branching = computed(() => branchingFor(saved.value, repoPath.value));
  const localBranches = computed(
    () => repo.branchInfo?.branches.filter((b) => b.kind === "local").map((b) => b.branch) ?? [],
  );

  function saveBranching(patch: Partial<RepoBranching>) {
    void settings.save(withBranching(patched(), repoPath.value, { ...branchingFor(patched(), repoPath.value), ...patch }));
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

  /** Branch names the pattern makes from the example messages. */
  const previewNames = ref<string[]>([]);
  let previewTimer: ReturnType<typeof setTimeout> | undefined;
  watch(
    () => [drafts.value.pattern, drafts.value.words] as const,
    ([pattern, words]) => {
      clearTimeout(previewTimer);
      if (!validPattern(pattern) || !validWords(words)) return;
      previewTimer = setTimeout(async () => {
        previewNames.value = await api.branchNamePreview(pattern, Math.round(words), nameExamples()).catch(() => []);
      }, 150);
    },
    { immediate: true },
  );

  const roles = computed(() => (repo.branchInfo ? resolveRoles(branching.value, repo.branchInfo) : null));
  const protectedList = computed(() => [...(roles.value?.protected ?? [])].join(", "));

  /** Today's branch name for each period, as option labels. */
  const periodExamples = computed(() => {
    const l = branching.value.layout;
    const today = new Date();
    return { day: periodName("day", l, today), week: periodName("week", l, today), sprint: periodName("sprint", l, today) };
  });

  // ----- About -----

  const about = ref<AboutInfo | null>(null);
  async function loadAbout() {
    try {
      about.value = await api.aboutInfo();
    } catch {
      /* About is informational only. */
    }
  }

  return {
    repoName,
    message,
    drafts,
    dirtyWhere,
    start,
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
  };
});
