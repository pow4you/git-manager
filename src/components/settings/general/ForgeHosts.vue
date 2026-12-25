<script setup lang="ts">
// Box: Your servers: which hosts besides github.com and gitlab.com run GitHub (Enterprise) or GitLab
// (self-hosted), or Gitea or Forgejo, where the app only signs in. One line per host with its kind and Remove, then a line to add one.
import { PlusIcon, XIcon } from "@lucide/vue";
import { computed, ref } from "vue";
import type { HostKind } from "@/gateway/app";
import { t } from "@/i18n";
import SettingRow from "../fields/SettingRow.vue";
import SettingsGroup from "../fields/SettingsGroup.vue";
import SettingSelect from "../fields/SettingSelect.vue";
import Button from "@/components/ui/Button.vue";
import SelectOption from "@/components/ui/SelectOption.vue";
import { useAppVM } from "@/viewmodels/app";

const form = useAppVM().form;
const settings = useAppVM();
const KINDS: { kind: HostKind; label: string }[] = [
  { kind: "github", label: "GitHub" },
  { kind: "gitlab", label: "GitLab" },
  { kind: "gitea", label: "Gitea or Forgejo" },
];

const rules = computed(() => Object.entries(settings.values.forgeHosts));
const newHost = ref("");
const newKind = ref<HostKind>("gitlab");

function save(hosts: Record<string, HostKind>) {
  form.update({ forgeHosts: hosts });
}

function setKind(host: string, kind: HostKind) {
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
  <SettingsGroup :title="t('settings.general.hosts')" :hint="t('settings.general.hostsHint')">
    <SettingRow v-for="[host, kind] in rules" :key="host" :label="host" div>
      <SettingSelect class="min-w-[9.5rem]" :model-value="kind" @update:model-value="setKind(host, $event as HostKind)">
        <SelectOption v-for="k in KINDS" :key="k.kind" :value="k.kind">{{ k.label }}</SelectOption>
      </SettingSelect>
      <Button variant="quiet" icon :title="t('settings.general.removeHost', { host })" :aria-label="t('settings.general.removeHost', { host })" @click="remove(host)"><XIcon :size="14" aria-hidden="true" /></Button>
    </SettingRow>
    <form class="flex items-center gap-8 py-8" @submit.prevent="add">
      <input v-model="newHost" class="flex-auto min-w-0 py-5 px-8 font-[family-name:inherit] text-[length:inherit] leading-[inherit] text-inherit bg-bg border border-border rounded-8" :aria-label="t('settings.general.hosts')" :placeholder="t('settings.general.hostName')" spellcheck="false" />
      <SettingSelect class="min-w-[9.5rem]" :model-value="newKind" @update:model-value="newKind = $event as HostKind">
        <SelectOption v-for="k in KINDS" :key="k.kind" :value="k.kind">{{ k.label }}</SelectOption>
      </SettingSelect>
      <Button type="submit" :disabled="!newHost.trim()"><PlusIcon :size="14" aria-hidden="true" />{{ t("settings.general.addHost") }}</Button>
    </form>
  </SettingsGroup>
</template>
