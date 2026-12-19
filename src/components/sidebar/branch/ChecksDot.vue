<script setup lang="ts">
// Element: a dot in the colour of the branch's CI checks; a click opens them.
import { computed } from "vue";
import type { Branch } from "@/api";
import { checksOf } from "@/menus";
import { useForgeStore } from "@/stores/forge";
import { useRepoStore } from "@/stores/repo";
import ChecksSummaryDot from "./ChecksSummaryDot.vue";

const props = defineProps<{ branch: Branch }>();
const forge = useForgeStore();
const repo = useRepoStore();

const checks = computed(() => checksOf(props.branch, repo.branchInfo, forge.status));
</script>

<template>
  <ChecksSummaryDot v-if="checks" :checks="checks" />
</template>
