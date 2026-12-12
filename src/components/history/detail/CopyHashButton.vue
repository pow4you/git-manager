<script setup lang="ts">
// Element: a commit's short hash; a click copies the full one.
import { t } from "@/i18n";

const props = defineProps<{ hash: string }>();

function copy() {
  void navigator.clipboard?.writeText(props.hash);
}
</script>

<template>
  <button class="link mono" :title="t('history.detail.copyHash')" @click="copy">{{ hash.slice(0, 10) }}</button>
</template>
