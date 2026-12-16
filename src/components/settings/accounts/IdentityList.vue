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
  <dl>
    <template v-for="r in rows" :key="r.label">
      <dt>{{ r.label }}</dt>
      <dd>
        <span v-if="r.s.value">{{ r.s.value }}</span>
        <span v-else class="muted">{{ t("settings.accounts.notSet") }}</span>
        <span v-if="r.s.scope" class="muted scope">{{ " " + t("settings.accounts.from", { scope: scopeText(r.s.scope) }) }}</span>
      </dd>
    </template>
  </dl>
</template>

<style scoped>
dl {
  display: grid;
  grid-template-columns: max-content 1fr;
  gap: var(--s2) var(--s13);
  margin: 0 0 var(--s8);
}

dt {
  color: var(--text-muted);
}

dd {
  margin: 0;
  user-select: text;
}

.scope {
  font-size: var(--fs-sm);
}
</style>
