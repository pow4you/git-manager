<script setup lang="ts">
// Element: a dot in the colour of the branch's CI checks; a click opens them.
import { computed } from "vue";
import type { Branch } from "@/api";
import { t } from "@/i18n";
import { checksOf } from "@/menus";
import { useGithubStore } from "@/stores/github";
import { useRepoStore } from "@/stores/repo";

const props = defineProps<{ branch: Branch }>();
const github = useGithubStore();
const repo = useRepoStore();

const checks = computed(() => checksOf(props.branch, repo.branchInfo, github.status));
const title = computed(() => {
  const c = checks.value;
  if (!c) return "";
  const parts = [];
  if (c.failed) parts.push(t("sidebar.checks.failed", { n: c.failed }));
  if (c.pending) parts.push(t("sidebar.checks.pending", { n: c.pending }));
  if (c.passed) parts.push(t("sidebar.checks.passed", { n: c.passed }));
  return t(c.url ? "sidebar.checks.titleOpen" : "sidebar.checks.title", { parts: parts.join(", ") });
});

function open() {
  if (checks.value?.url) github.open(checks.value.url);
}
</script>

<template>
  <span v-if="checks" class="ci" :class="checks.state" :title="title" @click.stop="open" />
</template>

<style scoped>
.ci {
  flex: none;
  width: 0.5rem;
  height: 0.5rem;
  border-radius: 50%;
  cursor: pointer;
}

.ci.success {
  background: var(--ok);
}

.ci.failure {
  background: var(--danger);
}

.ci.pending {
  background: var(--warn);
}
</style>
