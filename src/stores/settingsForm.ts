import { defineStore } from "pinia";
import { ref } from "vue";
import type { AboutInfo, BranchLayout, Ide, RepoBranching, Settings } from "@/gateway/app";
import { t } from "@/i18n";
import { branchingFor, withBranching } from "@/layout";
import { useReposStore } from "./repos";
import { useSettingsStore } from "./settings";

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
export const storedWords = (w: number) => (Math.round(w) === 4 ? 0 : Math.round(w));
export const validSprintDays = (d: number) => Number.isFinite(d) && Math.round(d) >= 0 && Math.round(d) <= 90;

/** Example commit messages the branch-name preview names. */
export const nameExamples = () => [
  t("settings.branches.exampleMessages.first"),
  t("settings.branches.exampleMessages.second"),
  t("settings.branches.exampleMessages.third"),
];

/** The key `repoIde` keeps this repository under: the saved one whatever its case. */
export function repoKeyIn(s: Settings, repoPath: string) {
  return Object.keys(s.repoIde).find((k) => k.toLowerCase() === repoPath.toLowerCase()) ?? repoPath;
}

/** The drafts as saved. */
export function savedValues(s: Settings, repoPath: string): Drafts {
  const own = s.repoIde[repoKeyIn(s, repoPath)];
  const b = branchingFor(s, repoPath);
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

/** Saved settings with every valid draft applied. */
export function patched(s: Settings, d: Drafts, repoPath: string): Settings {
  const repoKey = repoKeyIn(s, repoPath);
  const next: Settings = { ...s, repoIde: { ...s.repoIde } };
  if (validDays(d.staleDays)) next.staleDays = Math.round(d.staleDays);
  if (validFetchMinutes(d.fetchMinutes)) next.fetchMinutes = Math.round(d.fetchMinutes);
  if (validArchiveDays(d.archiveDays)) next.archiveDays = Math.round(d.archiveDays);
  if (s.ide?.id === "custom")
    next.ide = { ...s.ide, name: d.globalName.trim() || t("settings.ide.customName"), command: d.globalCommand };
  const own = s.repoIde[repoKey];
  if (own?.id === "custom")
    next.repoIde[repoKey] = { ...own, name: d.repoName.trim() || t("settings.ide.customName"), command: d.repoCommand };
  const b = branchingFor(s, repoPath);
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
  return JSON.stringify(nb) === JSON.stringify(b) ? next : withBranching(next, repoPath, nb);
}

/**
 * The Settings view: drafts of its text fields, the IDEs found on this computer, About, and how
 * the last test or scan went. Plain state; the app view-model (`form`) edits and saves.
 */
export const useSettingsFormStore = defineStore("settingsForm", () => {
  /** A message about the last test or scan, cleared when the section changes. */
  const message = ref<{ text: string; error: boolean } | null>(null);
  /** From what is saved; Settings opening starts them again. */
  const drafts = ref<Drafts>(savedValues(useSettingsStore().values, useReposStore().current?.path ?? ""));
  const ides = ref<Ide[]>([]);
  const scanning = ref(false);
  const testing = ref(false);
  /** Branch names the pattern makes from the example messages. */
  const previewNames = ref<string[]>([]);
  const about = ref<AboutInfo | null>(null);

  return { message, drafts, ides, scanning, testing, previewNames, about };
});
