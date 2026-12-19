<script setup lang="ts">
// Box: Updates: Git Manager's version and the newest release, the tools it runs (git, Git
// Credential Manager) with Install or Update, and how often and what to look for.
import { DownloadIcon, RefreshCwIcon, SquareArrowOutUpRightIcon } from "@lucide/vue";
import { onMounted } from "vue";
import { openUrl } from "@tauri-apps/plugin-opener";
import type { Settings, Tool } from "@/api";
import { t } from "@/i18n";
import { useSettingsStore } from "@/stores/settings";
import { useSettingsFormStore } from "@/stores/settingsForm";
import { useUpdatesStore } from "@/stores/updates";
import Button from "@/components/ui/Button.vue";
import SelectOption from "@/components/ui/SelectOption.vue";
import CheckRow from "../fields/CheckRow.vue";
import SectionTitle from "../fields/SectionTitle.vue";
import SettingNote from "../fields/SettingNote.vue";
import SettingRow from "../fields/SettingRow.vue";
import SettingSelect from "../fields/SettingSelect.vue";
import SubTitle from "../fields/SubTitle.vue";

const form = useSettingsFormStore();
const settings = useSettingsStore();
const updates = useUpdatesStore();
onMounted(() => void updates.check());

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

    <SubTitle>{{ t("settings.updates.app") }}</SubTitle>
    <SettingRow :label="t('settings.updates.thisVersion')" div>
      <span class="flex items-center gap-8 flex-wrap">
        <span class="select-text">{{ updates.status?.app.version ?? "..." }}</span>
        <template v-if="updates.status?.app.outdated">
          <span class="text-accent">{{ t("settings.updates.appNewer", { latest: updates.status.app.latest ?? "" }) }}</span>
          <Button v-if="updates.status.app.url" variant="primary" @click="openUrl(updates.status.app.url)"><DownloadIcon :size="14" aria-hidden="true" />{{ t("settings.updates.download") }}</Button>
        </template>
        <Button :disabled="updates.checking" @click="updates.check(true)">
          <RefreshCwIcon :size="14" aria-hidden="true" />
          {{ updates.checking ? t("settings.updates.checking") : t("settings.updates.checkNow") }}
        </Button>
      </span>
    </SettingRow>
    <SettingRow :label="t('settings.updates.channel')">
      <SettingSelect
        :model-value="settings.values.releaseChannel"
        @update:model-value="form.update({ releaseChannel: $event as Settings['releaseChannel'] })"
      >
        <SelectOption v-for="c in CHANNELS" :key="c" :value="c">{{ t(`settings.updates.channels.${c || "default"}`) }}</SelectOption>
      </SettingSelect>
    </SettingRow>

    <SubTitle>{{ t("settings.updates.tools") }}</SubTitle>
    <SettingRow v-for="tool in updates.tools" :key="tool.id" :label="tool.name" div>
      <span class="flex flex-col gap-2">
        <span class="flex items-center gap-8 flex-wrap">
          <span class="select-text" :class="!tool.version ? 'text-danger' : tool.outdated || tool.desktopCopy ? 'text-accent' : ''">{{ state(tool) }}</span>
          <template v-if="wantsAction(tool) || updates.failed === tool.id">
            <!-- After a failure the way out comes first: the download page, in the browser. -->
            <Button
              v-if="updates.failed === tool.id || !tool.canInstall"
              :variant="updates.failed === tool.id ? 'primary' : undefined"
              @click="openUrl(tool.page)"
            >
              <SquareArrowOutUpRightIcon :size="14" aria-hidden="true" />
              {{ t("settings.updates.downloadPage") }}
            </Button>
            <Button
              v-if="tool.canInstall"
              :variant="updates.failed === tool.id ? undefined : 'primary'"
              :disabled="!!updates.installing"
              @click="updates.install(tool.id)"
            >
              <DownloadIcon :size="14" aria-hidden="true" />
              {{
                updates.installing === tool.id
                  ? t("settings.updates.installing")
                  : updates.failed === tool.id
                    ? t("settings.updates.retry")
                    : action(tool)
              }}
            </Button>
          </template>
        </span>
        <!-- A failure shakes once, says what failed, and has the detail small under it. -->
        <span v-if="updates.failed === tool.id && updates.message?.error" :key="updates.message.text" role="alert" class="flex flex-col animate-shake">
          <span class="text-danger font-bold">{{ tool.version ? t("settings.updates.updateFailed") : t("settings.updates.installFailed") }}</span>
          <span class="text-12 text-danger whitespace-pre-wrap [overflow-wrap:anywhere] select-text">{{ updates.message.text }}</span>
        </span>
        <span class="text-12 text-muted">
          {{ tool.purpose }}<template v-if="tool.path"> · <span class="font-mono select-text [overflow-wrap:anywhere]">{{ tool.path }}</span></template>
        </span>
      </span>
    </SettingRow>
    <SettingNote v-if="updates.installing">{{ t("settings.updates.installingNote") }}</SettingNote>
    <SettingNote v-if="updates.message && !updates.failed" :error="updates.message.error" class="whitespace-pre-wrap select-text">{{ updates.message.text }}</SettingNote>

    <SubTitle>{{ t("settings.updates.when") }}</SubTitle>
    <CheckRow :model-value="settings.values.checkUpdates" @update:model-value="form.update({ checkUpdates: $event })">
      {{ t("settings.updates.checkUpdates") }}
    </CheckRow>
    <CheckRow :model-value="settings.values.askAtStartup" @update:model-value="form.update({ askAtStartup: $event })">
      {{ t("settings.updates.askAtStartup") }}
    </CheckRow>
    <p class="-mt-5 mb-8 ml-21 text-12 text-muted">{{ t("settings.updates.askAtStartupHint") }}</p>
  </section>
</template>
