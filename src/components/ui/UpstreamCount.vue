<script setup lang="ts">
// Element: commits not yet pushed (ahead) or not yet pulled (behind).
import { t } from "@/i18n";

defineProps<{ direction: "ahead" | "behind"; count: number }>();
</script>

<template>
  <span class="text-10 text-muted tabular-nums" :title="t(direction === 'ahead' ? 'sidebar.ahead' : 'sidebar.behind')"
    ><template v-if="direction === 'ahead'">&uarr;</template><template v-else>&darr;</template>{{ count }}</span
  >
</template>
