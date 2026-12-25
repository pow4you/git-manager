<script setup lang="ts">
// Element: name, email and GitHub or GitLab account, each with the git config it comes from.
import { computed } from "vue";
import { t } from "@/i18n";
import { useForgeVM } from "@/viewmodels/forge";
import SettingRow from "../fields/SettingRow.vue";

const forge = useForgeVM();

const rows = computed(() => {
  const id = forge.identity;
  if (!id) return [];
  return [
    { label: t("settings.accounts.name"), s: id.name },
    { label: t("settings.accounts.email"), s: id.email },
    { label: t("settings.accounts.login", { host: id.host }), s: id.login },
  ];
});

const scopeText = (scope: string) =>
  scope === "local" ? t("settings.accounts.scopeLocal") : scope === "global" ? t("settings.accounts.scopeGlobal") : scope;
</script>

<template>
  <SettingRow v-for="r in rows" :key="r.label" :label="r.label" :hint="r.s.scope ? t('settings.accounts.from', { scope: scopeText(r.s.scope) }) : undefined" div>
    <span class="select-text min-w-0 [overflow-wrap:anywhere]" :class="!r.s.value && 'text-muted'">{{ r.s.value || t("settings.accounts.notSet") }}</span>
  </SettingRow>
</template>
