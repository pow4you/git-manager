import { defineStore } from "pinia";
import { computed, ref, watch } from "vue";
import type { Settings } from "@/api";
import { api } from "@/api";
import { t } from "@/i18n";
import { readStored } from "@/persisted";
import { PALETTE_KEY, THEME_KEY, paletteCodec, setPalette, setTheme, themeCodec } from "@/theme";
import { useNoticesStore } from "./notices";
import { useReposStore } from "./repos";

/** App settings, and the IDE files open in for the current repository. */
export const useSettingsStore = defineStore("settings", () => {
  const notices = useNoticesStore();
  const repos = useReposStore();

  const values = ref<Settings>({
    staleDays: 90,
    refreshOnFocus: true,
    githubOnFocus: true,
    fetchMinutes: 10,
    theme: readStored(THEME_KEY, "system", themeCodec),
    palette: readStored(PALETTE_KEY, "classic", paletteCodec),
    ide: null,
    repoIde: {},
    repoBranching: {},
    authorPictures: true,
    graphStashes: true,
    logLevel: "",
    forgeHosts: {},
    offerReports: true,
    checkUpdates: true,
    askAtStartup: true,
    releaseChannel: "",
  });
  const staleDays = computed(() => values.value.staleDays);
  /** Label for every "Open in ..." button. */
  const ideName = ref(t("settings.ideFallback"));

  watch(() => values.value.theme, setTheme);
  watch(() => values.value.palette, setPalette);

  /** Throws, so the caller can report it together with the repository list. */
  async function load() {
    values.value = await api.getSettings();
  }

  async function save(next: Settings) {
    try {
      values.value = await api.saveSettings(next);
      void loadIdeName();
    } catch (e) {
      notices.fail(e);
    }
  }

  async function loadIdeName() {
    const repo = repos.current;
    if (!repo) return;
    try {
      const r = await api.resolveIde(repo.path);
      if (repos.current?.path === repo.path) ideName.value = r.choice?.name ?? t("settings.ideFallback");
    } catch {
      ideName.value = t("settings.ideFallback");
    }
  }

  return { values, staleDays, ideName, load, save, loadIdeName };
});
