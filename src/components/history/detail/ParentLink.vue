<script setup lang="ts">
// Element: a parent's short hash; a click selects it in the graph.
import { t } from "@/i18n";
import { useHistoryStore } from "@/stores/history";

defineProps<{ hash: string }>();
const history = useHistoryStore();
</script>

<template>
  <button class="link mono" :title="t('history.detail.goToParent')" @click="history.selectAndReveal(hash)">
    {{ hash.slice(0, 10) }}
  </button>
</template>
