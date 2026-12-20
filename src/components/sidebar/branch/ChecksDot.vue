<script setup lang="ts">
// Element: a dot in the colour of the branch's CI checks; a click opens them.
import { computed } from "vue";
import type { Branch } from "@/gateway/branches";
import { useForgeVM } from "@/viewmodels/forge";
import ChecksSummaryDot from "./ChecksSummaryDot.vue";

const props = defineProps<{ branch: Branch }>();
const forge = useForgeVM();

const checks = computed(() => forge.checksOfBranch(props.branch));
</script>

<template>
  <ChecksSummaryDot v-if="checks" :checks="checks" />
</template>
