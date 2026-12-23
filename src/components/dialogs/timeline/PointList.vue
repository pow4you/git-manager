<script setup lang="ts">
// Box: the moments, newest first, under their days.
import { formatDay } from "@/format";
import { t } from "@/i18n";
import PointRow from "./PointRow.vue";
import { useTimeline } from "./timeline";

const d = useTimeline();
</script>

<template>
  <div class="overflow-auto border border-border rounded-8" role="listbox" :aria-label="t('dialogs.timeline.tabs.moments')">
    <p v-if="!d.timeline && !d.error" class="p-8 text-muted">{{ t("dialogs.timeline.loading") }}</p>
    <section v-for="day in d.days" :key="day.time">
      <h3 class="sticky top-0 m-0 py-3 px-8 bg-bg-subtle text-10 font-semibold text-muted">{{ formatDay(day.time) }}</h3>
      <PointRow v-for="p in day.items" :key="p.id" :point="p" />
    </section>
  </div>
</template>
