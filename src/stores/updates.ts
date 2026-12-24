import { defineStore } from "pinia";
import { computed, ref } from "vue";
import type { Tool, UpdateStatus } from "@/gateway/app";
import { json, usePersisted } from "@/persisted";

/** Something to offer: a missing tool, a newer tool, or a newer Git Manager. */
export interface Offer {
  /** What it is and which version, so "Not now" on one version does not hide the next one. */
  key: string;
  kind: "missing" | "tool" | "app";
  tool?: Tool;
}

/**
 * Updates: the tools Git Manager runs and newer versions of them and of the app, and what to
 * offer. Plain state and getters; the app view-model looks, installs and offers.
 */
export const useUpdatesStore = defineStore("updates", () => {
  const status = ref<UpdateStatus | null>(null);
  const checking = ref(false);
  const installing = ref<Tool["id"] | null>(null);
  /** What the last check or install said. */
  const message = ref<{ text: string; error: boolean } | null>(null);
  /** The tool whose last install or update failed: Retry and the download page are offered. */
  const failed = ref<Tool["id"] | null>(null);
  /** Offers answered with "Not now", by key; a newer version is offered again. */
  const dismissed = usePersisted<string[]>("dismissed-updates", [], json());

  const tools = computed(() => status.value?.tools ?? []);
  const git = computed(() => tools.value.find((tl) => tl.id === "git") ?? null);
  /** Git is known to be missing (not just not checked yet). */
  const noGit = computed(() => !!status.value && !git.value?.version);

  /** Everything there is to offer, answered or not. */
  const offers = computed<Offer[]>(() => {
    const s = status.value;
    if (!s) return [];
    const out: Offer[] = [];
    for (const tool of s.tools) {
      // Without git there is no Git Credential Manager to look for either: installing Git brings both.
      if (!tool.version) {
        if (tool.id === "git" || git.value?.version) out.push({ key: `missing:${tool.id}`, kind: "missing", tool });
      } else if (tool.outdated || tool.desktopCopy) {
        out.push({ key: `${tool.id}:${tool.desktopCopy ? "desktop" : tool.latest}`, kind: "tool", tool });
      }
    }
    if (s.app.outdated && s.app.latest) out.push({ key: `app:${s.app.latest}`, kind: "app" });
    return out;
  });
  /** Offers not answered with "Not now" yet. Missing git is always offered. */
  const pending = computed(() => offers.value.filter((o) => o.key === "missing:git" || !dismissed.value.includes(o.key)));
  /** What is brought up without being asked: missing git and a new Git Manager. Not newer
   * tools, nor Git Credential Manager: signing in works without it. */
  const unasked = computed(() => pending.value.filter((o) => o.kind !== "tool" && o.tool?.id !== "gcm"));

  return { status, checking, installing, message, failed, dismissed, tools, git, noGit, offers, pending, unasked };
});
