<script setup lang="ts">
// Element: the dot of one commit's checks (passed, failed, running) with their counts as its
// tooltip; a click opens the first failing one, else the first.
import { computed } from "vue";
import type { Checks } from "@/api";
import { t } from "@/i18n";
import { useGithubStore } from "@/stores/github";
import StatusDot from "@/components/ui/StatusDot.vue";

const props = defineProps<{ checks: Checks }>();
const github = useGithubStore();

const title = computed(() => {
  const c = props.checks;
  const parts = [];
  if (c.failed) parts.push(t("sidebar.checks.failed", { n: c.failed }));
  if (c.pending) parts.push(t("sidebar.checks.pending", { n: c.pending }));
  if (c.passed) parts.push(t("sidebar.checks.passed", { n: c.passed }));
  return t(c.url ? "sidebar.checks.titleOpen" : "sidebar.checks.title", { parts: parts.join(", ") });
});

function open() {
  if (props.checks.url) github.open(props.checks.url);
}
</script>

<template>
  <StatusDot :state="checks.state" :title="title" :clickable="!!checks.url" @open="open" />
</template>
