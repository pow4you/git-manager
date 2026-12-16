<script setup lang="ts">
// Box: Hosts: which hosts besides github.com and gitlab.com run GitHub (Enterprise) or GitLab
// (self-hosted). One line per host with its kind and Remove, then a line to add one.
import { computed, ref } from "vue";
import type { ForgeKind } from "@/api";
import { t } from "@/i18n";
import { useSettingsStore } from "@/stores/settings";
import { useSettingsFormStore } from "@/stores/settingsForm";
import SettingHint from "../fields/SettingHint.vue";
import SettingRow from "../fields/SettingRow.vue";
import SettingSelect from "../fields/SettingSelect.vue";
import SelectOption from "@/components/ui/SelectOption.vue";

const form = useSettingsFormStore();
const settings = useSettingsStore();
const KINDS: { kind: ForgeKind; label: string }[] = [
  { kind: "github", label: "GitHub" },
  { kind: "gitlab", label: "GitLab" },
];

const rules = computed(() => Object.entries(settings.values.forgeHosts));
const newHost = ref("");
const newKind = ref<ForgeKind>("gitlab");

function save(hosts: Record<string, ForgeKind>) {
  form.update({ forgeHosts: hosts });
}

function setKind(host: string, kind: ForgeKind) {
  save({ ...settings.values.forgeHosts, [host]: kind });
}

function remove(host: string) {
  const { [host]: _, ...rest } = settings.values.forgeHosts;
  save(rest);
}

function add() {
  const host = newHost.value.trim().toLowerCase();
  if (!host) return;
  save({ ...settings.values.forgeHosts, [host]: newKind.value });
  newHost.value = "";
}
</script>

<template>
  <SettingRow :label="t('settings.general.hosts')" div>
    <div class="hosts">
      <div v-for="[host, kind] in rules" :key="host" class="line">
        <span class="host">{{ host }}</span>
        <SettingSelect
          class="kind"
          :model-value="kind"
          @update:model-value="setKind(host, $event as ForgeKind)"
        >
          <SelectOption v-for="k in KINDS" :key="k.kind" :value="k.kind">{{ k.label }}</SelectOption>
        </SettingSelect>
        <button type="button" class="quiet" @click="remove(host)">{{ t("settings.general.removeHost", { host }) }}</button>
      </div>
      <form class="line" @submit.prevent="add">
        <input v-model="newHost" class="host-input" :placeholder="t('settings.general.hostName')" spellcheck="false" />
        <SettingSelect class="kind" :model-value="newKind" @update:model-value="newKind = $event as ForgeKind">
          <SelectOption v-for="k in KINDS" :key="k.kind" :value="k.kind">{{ k.label }}</SelectOption>
        </SettingSelect>
        <button type="submit" :disabled="!newHost.trim()">{{ t("settings.general.addHost") }}</button>
      </form>
    </div>
    <SettingHint>{{ t("settings.general.hostsHint") }}</SettingHint>
  </SettingRow>
</template>

<style scoped>
.hosts {
  display: flex;
  flex-direction: column;
  gap: var(--s5);
}

.line {
  display: flex;
  align-items: center;
  gap: var(--s8);
}

.host {
  min-width: 13rem;
}

.host-input {
  font: inherit;
  color: inherit;
  background: var(--bg);
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
  padding: var(--s5) var(--s8);
  min-width: 13rem;
}

.kind {
  min-width: 7rem;
}
</style>
