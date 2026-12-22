<script setup lang="ts">
// Element: when the item is due, and how long until then; kept current.
import { ClockIcon } from "@lucide/vue";
import { computed } from "vue";
import type { QueueItem } from "@/api";
import { useTick } from "@/composables/useTick";
import { formatWhen, relativeTime } from "@/format";

const props = defineProps<{ item: QueueItem }>();
const tick = useTick();

const text = computed(() => (tick.value, `${formatWhen(props.item.due)} (${relativeTime(props.item.due)})`));
</script>

<template>
  <span><ClockIcon :size="12" class="align-[-0.125rem]" /> {{ text }}</span>
</template>
