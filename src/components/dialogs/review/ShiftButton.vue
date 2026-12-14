<script setup lang="ts">
// Element: Commit earlier (`by` -1) or later (1): swaps the commit with its neighbour on its branch.
import { computed } from "vue";
import { ChevronLeftIcon, ChevronRightIcon } from "lucide-vue-next";
import { t } from "@/i18n";
import { type Group, useReview } from "./review";

const props = defineProps<{ group: Group; by: -1 | 1 }>();
const r = useReview();
const edge = computed(() => {
  const same = r.groupsOf(props.group.lane);
  return same[props.by < 0 ? 0 : same.length - 1] === props.group;
});
</script>

<template>
  <button
    class="icon"
    :disabled="edge || r.busy"
    :title="by < 0 ? t('dialogs.review.earlier') : t('dialogs.review.later')"
    @click="r.shift(group, by)"
  >
    <ChevronLeftIcon v-if="by < 0" :size="14" />
    <ChevronRightIcon v-else :size="14" />
  </button>
</template>

<style scoped>
.icon {
  display: inline-grid;
  place-items: center;
  padding: var(--s2);
}
</style>
