<script setup lang="ts">
// Box: General: theme (System, Light or Dark), colour palette, graph lanes, text size, row height and zoom, saved at once; when remote branches count as stale, staying in sync (background fetch,
// reloading on focus), which hosts run GitHub or GitLab, what the history graph shows, and how
// much goes into the log files.
import { t } from "@/i18n";
import type { LogLevel, Settings } from "@/api";
import Button from "@/components/ui/Button.vue";
import CheckRow from "../fields/CheckRow.vue";
import DraftInput from "../fields/DraftInput.vue";
import SectionTitle from "../fields/SectionTitle.vue";
import SettingHint from "../fields/SettingHint.vue";
import SettingRow from "../fields/SettingRow.vue";
import SettingSelect from "../fields/SettingSelect.vue";


import ForgeHostsRow from "./ForgeHostsRow.vue";
import SelectOption from "@/components/ui/SelectOption.vue";
import { DENSITIES, LANE_COLORS, TEXT_SIZES } from "@/display";
import { PALETTES } from "@/theme";
import { ZOOM_STEPS, zoomLabel } from "@/zoom";
import { useAppVM } from "@/viewmodels/app";

const form = useAppVM().form;
const settings = useAppVM();
const THEMES: Settings["theme"][] = ["system", "light", "dark"];
const LOG_LEVELS: LogLevel[] = ["", "error", "warn", "info", "debug", "trace"];
</script>

<template>
  <section>
    <SectionTitle>{{ t("settings.sections.general") }}</SectionTitle>
    <SettingRow :label="t('settings.general.theme')" div>
      <span
        class="inline-flex justify-self-start p-2 gap-2 border border-border rounded-8 bg-bg-subtle"
        role="radiogroup"
        :aria-label="t('settings.general.theme')"
      >
        <Button
          v-for="th in THEMES"
          :key="th"
          variant="tab"
          role="radio"
          :aria-checked="settings.values.theme === th"
          :active="settings.values.theme === th"
          class="py-2 px-13"
          @click="form.update({ theme: th })"
        >
          {{ t(`settings.general.themes.${th}`) }}
        </Button>
      </span>
    </SettingRow>
    <SettingRow :label="t('settings.general.palette')" div>
      <span class="flex flex-wrap gap-8" role="radiogroup" :aria-label="t('settings.general.palette')">
        <!-- Each preview carries its own data-palette, so it shows that palette's colours. -->
        <Button
          v-for="p in PALETTES"
          :key="p"
          variant="quiet"
          role="radio"
          :aria-checked="settings.values.palette === p"
          class="flex-col items-start gap-5 h-auto p-5 border-border aria-checked:border-accent aria-checked:shadow-[0_0_0_0.0625rem_var(--accent)]"
          @click="form.update({ palette: p })"
        >
          <span
            :data-palette="p"
            class="flex w-[5.5625rem] h-34 overflow-hidden rounded-8 border border-border bg-bg"
            aria-hidden="true"
          >
            <span class="w-21 bg-surface-sidebar border-r border-(--sidebar-border)" />
            <span class="flex flex-col flex-auto min-w-0">
              <span class="h-8 bg-surface-toolbar border-b border-(--toolbar-border)" />
              <span class="flex flex-auto items-center gap-3 px-5">
                <span class="size-5 rounded-full bg-accent" />
                <span class="h-3 flex-auto rounded-full bg-muted" />
              </span>
            </span>
          </span>
          {{ t(`settings.general.palettes.${p}`) }}
        </Button>
      </span>
      <SettingHint>{{ t("settings.general.paletteHint") }}</SettingHint>
    </SettingRow>
    <SettingRow :label="t('settings.general.laneColors')">
      <SettingSelect :model-value="settings.values.laneColors" @update:model-value="form.update({ laneColors: $event as Settings['laneColors'] })">
        <SelectOption v-for="o in LANE_COLORS" :key="o" :value="o">{{ t(`settings.general.laneChoices.${o}`) }}</SelectOption>
      </SettingSelect>
    </SettingRow>
    <SettingRow :label="t('settings.general.textSize')">
      <SettingSelect :model-value="settings.values.textSize" @update:model-value="form.update({ textSize: $event as Settings['textSize'] })">
        <SelectOption v-for="o in TEXT_SIZES" :key="o" :value="o">{{ t(`settings.general.textSizes.${o}`) }}</SelectOption>
      </SettingSelect>
      <SettingHint>{{ t("settings.general.textSizeHint") }}</SettingHint>
    </SettingRow>
    <SettingRow :label="t('settings.general.density')">
      <SettingSelect :model-value="settings.values.density" @update:model-value="form.update({ density: $event as Settings['density'] })">
        <SelectOption v-for="o in DENSITIES" :key="o" :value="o">{{ t(`settings.general.densities.${o}`) }}</SelectOption>
      </SettingSelect>
    </SettingRow>
    <SettingRow :label="t('settings.general.zoom')">
      <SettingSelect :model-value="String(settings.values.zoom)" @update:model-value="form.update({ zoom: Number($event) })">
        <SelectOption v-for="z in ZOOM_STEPS" :key="z" :value="String(z)">{{ zoomLabel(z) }}</SelectOption>
      </SettingSelect>
      <SettingHint>{{ t("settings.general.zoomHint") }}</SettingHint>
    </SettingRow>
    <SettingRow :label="t('settings.general.stale')">
      <span>
        {{ t("settings.general.staleBefore") }}
        <DraftInput field="staleDays" num min="1" max="3650" />
        {{ t("settings.general.staleAfter") }}
      </span>
      <SettingHint>{{ t("settings.general.staleHint") }}</SettingHint>
    </SettingRow>
    <SettingRow :label="t('settings.general.archive')">
      <span>
        {{ t("settings.general.archiveBefore") }}
        <DraftInput field="archiveDays" num min="0" max="3650" />
        {{ t("settings.general.archiveAfter") }}
      </span>
      <SettingHint>{{ t("settings.general.archiveHint") }}</SettingHint>
    </SettingRow>
    <SettingRow :label="t('settings.general.fetch')">
      <span>
        {{ t("settings.general.fetchBefore") }}
        <DraftInput field="fetchMinutes" num min="0" max="1440" />
        {{ t("settings.general.fetchAfter") }}
      </span>
      <SettingHint>{{ t("settings.general.fetchHint") }}</SettingHint>
    </SettingRow>
    <CheckRow
      :model-value="settings.values.refreshOnFocus"
      @update:model-value="form.update({ refreshOnFocus: $event })"
      >{{ t("settings.general.refreshOnFocus") }}</CheckRow
    >
    <CheckRow
      :model-value="settings.values.githubOnFocus"
      :disabled="!settings.values.refreshOnFocus"
      @update:model-value="form.update({ githubOnFocus: $event })"
      >{{ t("settings.general.githubOnFocus") }}</CheckRow
    >
    <ForgeHostsRow />
    <CheckRow
      :model-value="settings.values.authorPictures"
      @update:model-value="form.update({ authorPictures: $event })"
      >{{ t("settings.general.authorPictures") }}</CheckRow
    >
    <CheckRow
      :model-value="settings.values.graphStashes"
      @update:model-value="form.update({ graphStashes: $event })"
      >{{ t("settings.general.graphStashes") }}</CheckRow
    >
    <CheckRow
      :model-value="settings.values.offerReports"
      @update:model-value="form.update({ offerReports: $event })"
      >{{ t("settings.general.offerReports") }}</CheckRow
    >
    <p class="-mt-5 mb-8 ml-21 text-12 text-muted">{{ t("settings.general.offerReportsHint") }}</p>
    <SettingRow :label="t('settings.general.logLevel')">
      <SettingSelect
        :model-value="settings.values.logLevel"
        @update:model-value="form.update({ logLevel: $event as LogLevel })"
      >
        <SelectOption v-for="l in LOG_LEVELS" :key="l" :value="l">{{ t(`settings.general.logLevels.${l || "default"}`) }}</SelectOption>
      </SettingSelect>
      <SettingHint>{{ t("settings.general.logLevelHint") }}</SettingHint>
    </SettingRow>
  </section>
</template>
