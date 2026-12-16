<script setup lang="ts">
// Box: links to the parents of a commit, or a note that it has none.
import { t } from "@/i18n";
import ParentLink from "./ParentLink.vue";

defineProps<{ parents: string[] }>();
</script>

<template>
  <span v-if="parents.length === 0" class="muted">{{ t("history.detail.noParent") }}</span>
  <ParentLink v-for="p in parents" :key="p" class="parent" :hash="p" />
</template>

<style scoped>
.parent + .parent {
  margin-left: var(--s8);
}
</style>
