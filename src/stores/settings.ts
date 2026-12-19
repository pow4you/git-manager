import { defineStore } from "pinia";
import { computed, ref, watch } from "vue";
import type { Settings } from "@/api";
import { api } from "@/api";
import { t } from "@/i18n";
import { readStored } from "@/persisted";
import { PALETTE_KEY, THEME_KEY, paletteCodec, setPalette, setTheme, themeCodec } from "@/theme";
import { ZOOM_KEY, applyZoom, stepZoom, zoomCodec } from "@/zoom";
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
    archiveDays: 30,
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
    zoom: readStored(ZOOM_KEY, 1, zoomCodec),
  });
  const staleDays = computed(() => values.value.staleDays);
  /** Label for every "Open in ..." button. */
  const ideName = ref(t("settings.ideFallback"));

  watch(() => values.value.theme, setTheme);
  watch(() => values.value.palette, setPalette);
  watch(() => values.value.zoom, applyZoom);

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

  /** Counts zoom presses, so the zoom indicator shows (even at either end, where nothing changes). */
  const zoomed = ref(0);

  /** Ctrl+= and Ctrl+- (dir), or back to 100 % (0): shown at once, then saved. */
  function zoom(dir: -1 | 0 | 1) {
    zoomed.value++;
    const next = dir === 0 ? 1 : stepZoom(values.value.zoom, dir);
    if (next === values.value.zoom) return;
    values.value = { ...values.value, zoom: next };
    void save(values.value);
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

  return { values, staleDays, ideName, load, save, zoom, zoomed, loadIdeName };
});
