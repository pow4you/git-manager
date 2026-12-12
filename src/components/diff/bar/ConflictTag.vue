<script setup lang="ts">
// Element: the file is in conflict.
import { useDiff } from "@/composables/useDiff";
import { t } from "@/i18n";

const diff = useDiff();
</script>

<template>
  <span v-if="diff.conflicted" class="badge stale">{{ t("diff.conflictTag") }}</span>
</template>
