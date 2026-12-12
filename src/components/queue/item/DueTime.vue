<script setup lang="ts">
// Element: when the item is due, and how long until then; kept current.
import { ClockIcon } from "lucide-vue-next";
import { computed } from "vue";
import type { QueueItem } from "@/api";
import { useTick } from "@/composables/useTick";
import { formatWhen, relative } from "@/when";

const props = defineProps<{ item: QueueItem }>();
const tick = useTick();

const text = computed(() => (tick.value, `${formatWhen(props.item.due)} (${relative(props.item.due)})`));
</script>

<template>
  <span><ClockIcon :size="12" class="inline" /> {{ text }}</span>
</template>

<style scoped>
.inline {
  vertical-align: -0.125rem;
}
</style>
