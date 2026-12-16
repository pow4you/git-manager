<script setup lang="ts">
// Element: name, email and GitHub or GitLab account, each with the git config it comes from.
import { computed } from "vue";
import { t } from "@/i18n";
import { useGithubStore } from "@/stores/github";

const github = useGithubStore();

const rows = computed(() => {
  const id = github.identity;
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
  <dl class="grid grid-cols-[max-content_1fr] gap-y-2 gap-x-13 mt-0 mx-0 mb-8">
    <template v-for="r in rows" :key="r.label">
      <dt class="text-muted">{{ r.label }}</dt>
      <dd class="m-0 select-text">
        <span v-if="r.s.value">{{ r.s.value }}</span>
        <span v-else class="text-muted">{{ t("settings.accounts.notSet") }}</span>
        <span v-if="r.s.scope" class="text-muted text-12">{{ " " + t("settings.accounts.from", { scope: scopeText(r.s.scope) }) }}</span>
      </dd>
    </template>
  </dl>
</template>

