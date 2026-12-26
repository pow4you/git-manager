import { defineStore } from "pinia";
import { computed, ref } from "vue";
import type { Settings, SystemDisplay } from "@/gateway/app";
import { storedDisplay } from "@/display";
import { t } from "@/i18n";
import { readStored } from "@/persisted";
import { PALETTE_KEY, THEME_KEY, paletteCodec, themeCodec } from "@/theme";
import { ZOOM_KEY, zoomCodec } from "@/zoom";

/**
 * App settings, and the IDE files open in for the current repository. Plain state; the app
 * view-model (`@/viewmodels/app`) loads and saves them.
 */
export const useSettingsStore = defineStore("settings", () => {
  const values = ref<Settings>({
    staleDays: 90,
    refreshOnFocus: true,
    githubOnFocus: true,
    fetchMinutes: 10,
    archiveDays: 30,
    theme: readStored(THEME_KEY, "system", themeCodec),
    palette: readStored(PALETTE_KEY, "classic", paletteCodec),
    ...storedDisplay(),
    ownDisplay: [],
    ide: null,
    repoIde: {},
    repoBranching: {},
    repoCommand: {},
    authorPictures: true,
    graphStashes: true,
    logLevel: "",
    forgeHosts: {},
    offerReports: true,
    checkUpdates: true,
    askAtStartup: true,
    releaseChannel: "",
    supportRequests: false,
    supportCommits: false,
    sounds: true,
    zoom: readStored(ZOOM_KEY, 1, zoomCodec),
  });
  /** The system's accessibility settings; null until they are read. */
  const system = ref<SystemDisplay | null>(null);
  const staleDays = computed(() => values.value.staleDays);
  /** Label for every "Open in ..." button. */
  const ideName = ref(t("settings.ideFallback"));
  /** Counts zoom presses, so the zoom indicator shows (even at either end, where nothing changes). */
  const zoomed = ref(0);

  return { values, system, staleDays, ideName, zoomed };
});
