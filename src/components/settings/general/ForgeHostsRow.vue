<script setup lang="ts">
// Box: Hosts: which hosts besides github.com and gitlab.com run GitHub (Enterprise) or GitLab
// (self-hosted), or Gitea or Forgejo, where the app only signs in. One line per host with its kind and Remove, then a line to add one.
import { PlusIcon, XIcon } from "@lucide/vue";
import { computed, ref } from "vue";
import type { HostKind } from "@/gateway/app";
import { t } from "@/i18n";


import SettingHint from "../fields/SettingHint.vue";
import SettingRow from "../fields/SettingRow.vue";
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
  <SettingRow :label="t('settings.general.hosts')" div>
    <div class="flex flex-col gap-5">
      <div v-for="[host, kind] in rules" :key="host" class="flex items-center gap-8">
        <span class="min-w-[13rem]">{{ host }}</span>
        <SettingSelect
          class="min-w-[7rem]"
          :model-value="kind"
          @update:model-value="setKind(host, $event as HostKind)"
        >
          <SelectOption v-for="k in KINDS" :key="k.kind" :value="k.kind">{{ k.label }}</SelectOption>
        </SettingSelect>
        <Button type="button" variant="quiet" @click="remove(host)"><XIcon :size="14" aria-hidden="true" />{{ t("settings.general.removeHost", { host }) }}</Button>
      </div>
      <form class="flex items-center gap-8" @submit.prevent="add">
        <input v-model="newHost" class="py-5 px-8 min-w-[13rem] font-[family-name:inherit] text-[length:inherit] leading-[inherit] text-inherit bg-bg border border-border rounded-8" :placeholder="t('settings.general.hostName')" spellcheck="false" />
        <SettingSelect class="min-w-[7rem]" :model-value="newKind" @update:model-value="newKind = $event as HostKind">
          <SelectOption v-for="k in KINDS" :key="k.kind" :value="k.kind">{{ k.label }}</SelectOption>
        </SettingSelect>
        <Button type="submit" :disabled="!newHost.trim()"><PlusIcon :size="14" aria-hidden="true" />{{ t("settings.general.addHost") }}</Button>
      </form>
    </div>
    <SettingHint>{{ t("settings.general.hostsHint") }}</SettingHint>
  </SettingRow>
</template>

