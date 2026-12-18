import { defineStore } from "pinia";
import { computed, ref, watch } from "vue";
import type { Tool, UpdateStatus } from "@/api";
import { api, errorText } from "@/api";
import { t } from "@/i18n";
import { json, usePersisted } from "@/persisted";
import { useDialogsStore } from "./dialogs";
import { useNoticesStore } from "./notices";
import { useSettingsStore } from "./settings";
import { useUiStore } from "./ui";

/** How often the running app looks again. */
const EVERY = 6 * 3600 * 1000;

/** Something to offer: a missing tool, a newer tool, or a newer Git Manager. */
export interface Offer {
  /** What it is and which version, so "Not now" on one version does not hide the next one. */
  key: string;
  kind: "missing" | "tool" | "app";
  tool?: Tool;
}

/**
 * Updates: the tools Git Manager runs and newer versions of them and of the app. Looked at on
 * start and every few hours. Only what the user needs is brought up unasked, once per version:
 * a missing tool and a new Git Manager (at start in the setup dialog, later as a notice). Newer
 * git and Git Credential Manager wait in Settings › Updates, which shows all of it and installs.
 */
export const useUpdatesStore = defineStore("updates", () => {
  const settings = useSettingsStore();
  const notices = useNoticesStore();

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
  /** What is brought up without being asked: missing tools and a new Git Manager, not newer tools. */
  const unasked = computed(() => pending.value.filter((o) => o.kind !== "tool"));

  async function check(force = false) {
    if (checking.value) return;
    checking.value = true;
    try {
      status.value = await api.updateStatus(settings.values.checkUpdates, force);
      if (force) {
        message.value = offers.value.length ? null : { text: t("settings.updates.allCurrent"), error: false };
        if (status.value.app.error) message.value = { text: status.value.app.error, error: true };
      }
    } catch (e) {
      message.value = { text: errorText(e), error: true };
    } finally {
      checking.value = false;
    }
  }

  async function install(id: Tool["id"]) {
    if (installing.value) return;
    installing.value = id;
    message.value = null;
    try {
      message.value = { text: await api.installTool(id), error: false };
      failed.value = null;
    } catch (e) {
      message.value = { text: errorText(e), error: true };
      failed.value = id;
    } finally {
      installing.value = null;
    }
    await check();
  }

  /** "Not now" on these offers: not offered again until a newer version. */
  function dismiss(list: Offer[]) {
    dismissed.value = [...new Set([...dismissed.value, ...list.map((o) => o.key)])].slice(-50);
  }

  // Another channel, or checks turned on or off: look again with it.
  watch(
    () => [settings.values.releaseChannel, settings.values.checkUpdates],
    () => {
      if (status.value) void check(true);
    },
  );

  let timer: ReturnType<typeof setInterval> | undefined;

  /**
   * On start (settings loaded, repository open): look, offer what was found in the setup dialog,
   * and keep looking every few hours, then with a notice.
   */
  async function start() {
    await check();
    if (unasked.value.length && (settings.values.askAtStartup || noGit.value)) useDialogsStore().open("setup");
    clearInterval(timer);
    timer = setInterval(async () => {
      if (!settings.values.checkUpdates) return;
      const before = new Set(unasked.value.map((o) => o.key));
      await check();
      const fresh = unasked.value.filter((o) => !before.has(o.key));
      if (fresh.length)
        notices.say(t("settings.updates.found"), {
          action: { label: t("settings.updates.show"), run: () => useUiStore().openSettings("updates") },
        });
    }, EVERY);
  }

  return { status, checking, installing, message, failed, tools, git, noGit, offers, pending, unasked, check, install, dismiss, start };
});
