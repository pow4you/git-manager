<script setup lang="ts">
// Element: why the forge (GitHub or GitLab) could not be read, cut to three lines; the tooltip
// has all of it. When the requests and checks shown are the last saved ones, says how old they are.
import { computed } from "vue";
import { relativeTime } from "@/api";
import { t } from "@/i18n";
import { useGithubStore } from "@/stores/github";

const github = useGithubStore();

const age = computed(() => {
  const st = github.status;
  return st?.stale && st.fetchedAt ? t("sidebar.forgeAge", { when: relativeTime(st.fetchedAt) }) : "";
});
</script>

<template>
  <p v-if="github.status?.error" class="gh-error" :title="github.status.error">
    {{ github.status.error }}<template v-if="age"> {{ age }}</template>
  </p>
</template>

<style scoped>
.gh-error {
  margin: 0 0 var(--s8);
  font-size: var(--fs-xs);
  color: var(--text-muted);
  display: -webkit-box;
  -webkit-line-clamp: 3;
  -webkit-box-orient: vertical;
  overflow: hidden;
}
</style>
