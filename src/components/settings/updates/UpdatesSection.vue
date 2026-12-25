<script setup lang="ts">
// Box: Updates: Git Manager's version and the newest release, the tools it runs (git, Git
// Credential Manager) with Install or Update, and how often and what to look for.
import { DownloadIcon, RefreshCwIcon, SquareArrowOutUpRightIcon } from "@lucide/vue";
import { onMounted, watch } from "vue";
import type { Settings, Tool } from "@/api";
import { knock } from "@/chime";
import { t } from "@/i18n";
import Button from "@/components/ui/Button.vue";
import SelectOption from "@/components/ui/SelectOption.vue";
import SectionTitle from "../fields/SectionTitle.vue";
import SettingNote from "../fields/SettingNote.vue";
import SettingRow from "../fields/SettingRow.vue";
import SettingsGroup from "../fields/SettingsGroup.vue";
import SettingSelect from "../fields/SettingSelect.vue";
import SwitchRow from "../fields/SwitchRow.vue";
import { useAppVM } from "@/viewmodels/app";

const form = useAppVM().form;
const settings = useAppVM();
const updates = useAppVM().updates;
const openUrl = settings.openPage;
onMounted(() => void updates.check());
// The failed tool's line shakes; this is its sound.
watch(
  () => updates.failed,
  (now) => now && knock(),
);

const CHANNELS: Settings["releaseChannel"][] = ["", "pre", "stable"];

/** What the tool's line says about its version. */
function state(tool: Tool) {
  if (!tool.version) return t("settings.updates.missing");
  if (tool.desktopCopy) return t("settings.updates.desktopCopy", { version: tool.version });
  if (tool.outdated) return t("settings.updates.newer", { version: tool.version, latest: tool.latest ?? "" });
  return tool.version;
}

/** The button's words: Install when missing (or only GitHub Desktop's copy), else Update. */
const action = (tool: Tool) => (!tool.version || tool.desktopCopy ? t("settings.updates.install") : t("settings.updates.update"));
const wantsAction = (tool: Tool) => !tool.version || tool.outdated || tool.desktopCopy;
</script>

<template>
  <section>
    <SectionTitle>{{ t("settings.sections.updates") }}</SectionTitle>
    <SettingsGroup :title="t('settings.updates.app')">
      <SettingRow
        :label="t('settings.updates.version', { version: updates.status?.app.version ?? '' })"
        :hint="updates.status?.app.outdated ? t('settings.updates.appNewer', { latest: updates.status.app.latest ?? '' }) : undefined"
        div
      >
        <Button v-if="updates.status?.app.outdated && updates.status.app.url" variant="primary" @click="openUrl(updates.status.app.url)"><DownloadIcon :size="14" aria-hidden="true" />{{ t("settings.updates.download") }}</Button>
        <Button :disabled="updates.checking" @click="updates.check(true)">
          <RefreshCwIcon :size="14" aria-hidden="true" />
          {{ updates.checking ? t("settings.updates.checking") : t("settings.updates.checkNow") }}
        </Button>
      </SettingRow>
      <SettingRow :label="t('settings.updates.channel')">
        <SettingSelect
          :model-value="settings.values.releaseChannel"
          @update:model-value="form.update({ releaseChannel: $event as Settings['releaseChannel'] })"
        >
          <SelectOption v-for="c in CHANNELS" :key="c" :value="c">{{ t(`settings.updates.channels.${c || "default"}`) }}</SelectOption>
        </SettingSelect>
      </SettingRow>
      <SwitchRow
        :model-value="settings.values.checkUpdates"
        :label="t('settings.updates.checkUpdates')"
        :hint="t('settings.updates.checkUpdatesHint')"
        @update:model-value="form.update({ checkUpdates: $event })"
      />
      <SwitchRow
        :model-value="settings.values.askAtStartup"
        :label="t('settings.updates.askAtStartup')"
        :hint="t('settings.updates.askAtStartupHint')"
        @update:model-value="form.update({ askAtStartup: $event })"
      />
    </SettingsGroup>
    <SettingsGroup :title="t('settings.updates.tools')">
      <div v-for="tool in updates.tools" :key="tool.id">
        <SettingRow :label="tool.name" :hint="tool.purpose" div>
          <span class="select-text" :class="!tool.version ? 'text-danger' : tool.outdated || tool.desktopCopy ? 'text-accent' : 'text-muted'" :title="tool.path ?? undefined">{{ state(tool) }}</span>
          <template v-if="wantsAction(tool) || updates.failed === tool.id">
            <!-- After a failure the way out comes first: the download page, in the browser. -->
            <Button v-if="updates.failed === tool.id || !tool.canInstall" :variant="updates.failed === tool.id ? 'primary' : undefined" @click="openUrl(tool.page)">
              <SquareArrowOutUpRightIcon :size="14" aria-hidden="true" />
              {{ t("settings.updates.downloadPage") }}
            </Button>
            <Button v-if="tool.canInstall" :variant="updates.failed === tool.id ? undefined : 'primary'" :disabled="!!updates.installing" @click="updates.install(tool.id)">
              <DownloadIcon :size="14" aria-hidden="true" />
              {{ updates.installing === tool.id ? t("settings.updates.installing") : updates.failed === tool.id ? t("settings.updates.retry") : action(tool) }}
            </Button>
          </template>
        </SettingRow>
        <!-- A failure shakes once, says what failed, and has the detail small under it. -->
        <div v-if="updates.failed === tool.id && updates.message?.error" :key="updates.message.text" role="alert" class="flex flex-col pb-8 animate-shake">
          <span class="text-danger font-bold">{{ tool.version ? t("settings.updates.updateFailed") : t("settings.updates.installFailed") }}</span>
          <span class="text-12 text-danger whitespace-pre-wrap [overflow-wrap:anywhere] select-text">{{ updates.message.text }}</span>
        </div>
      </div>
      <SettingNote v-if="updates.installing" class="my-8">{{ t("settings.updates.installingNote") }}</SettingNote>
    </SettingsGroup>
    <SettingNote v-if="updates.message && !updates.failed" :error="updates.message.error" class="whitespace-pre-wrap select-text">{{ updates.message.text }}</SettingNote>
  </section>
</template>
