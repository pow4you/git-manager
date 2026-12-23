<script setup lang="ts">
// Box: everything that can come back, newest first: what the Archive keeps, and lost commits and
// stashes. What git has to look for arrives a moment later.
import { t } from "@/i18n";
import ComebackRow from "./ComebackRow.vue";
import { useTimeline } from "./timeline";

const d = useTimeline();
</script>

<template>
  <div class="overflow-auto border border-border rounded-8">
    <ul class="list-none m-0 p-0"><ComebackRow v-for="c in d.list" :key="c.key" :item="c" /></ul>
    <p v-if="d.searching" class="m-0 p-8 text-muted" role="status">{{ t("dialogs.timeline.searching") }}</p>
    <p v-else-if="!d.list.length && !d.error" class="m-0 p-8 text-muted">{{ t("dialogs.timeline.nothing") }}</p>
  </div>
</template>
