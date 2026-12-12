<script setup lang="ts">
// Element: the commit is a merge, compared with its first parent.
import { useDiff } from "@/composables/useDiff";
import { t } from "@/i18n";

const diff = useDiff();
</script>

<template>
  <span v-if="diff.readonly && diff.firstParent" class="badge stale" :title="t('diff.mergeTagTitle')">{{
    t("diff.mergeTag")
  }}</span>
</template>
