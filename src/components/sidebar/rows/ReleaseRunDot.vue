<script setup lang="ts">
// Element: the state of the newest run its tag started (a turning ring while it runs); the
// tooltip lists the runs, a click opens the newest on the forge.
import { computed } from "vue";
import type { Release } from "@/api";
import { t } from "@/i18n";
import { useGithubStore } from "@/stores/github";
import StatusDot from "@/components/ui/StatusDot.vue";

const props = defineProps<{ release: Release }>();
const github = useGithubStore();

const newest = computed(() => props.release.runs[0]);
const title = computed(() =>
  [
    t("forge.release.runsTitle", { tag: props.release.tag }),
    ...props.release.runs.map((p) => t("forge.release.runLine", { name: p.name, number: p.number, state: t(`forge.pipeline.${p.state}`) })),
    t("forge.release.runOpen"),
  ].join("\n"),
);
</script>

<template>
  <StatusDot v-if="newest" :state="newest.state" :title="title" clickable @open="github.open(newest.url)" />
</template>
