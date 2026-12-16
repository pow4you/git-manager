<script setup lang="ts">
// Box: the card of a queued item: what kind it is (a commit or a push), what it does (e.g. "Push
// feature to origin") with more about it in the slot, and its buttons (slot `actions`). The item
// colours the card's edge or fill with a class.
import { GitCommitHorizontalIcon, UploadIcon } from "lucide-vue-next";
import { useAttrs } from "vue";
import type { QueueItem } from "@/api";
import { cn } from "@/cn";

defineOptions({ inheritAttrs: false });
defineProps<{ item: QueueItem }>();
const attrs = useAttrs();
</script>

<template>
  <article v-bind="{ ...attrs, class: cn('flex gap-8 items-start p-8 mb-5 border border-border rounded-8 bg-bg', attrs.class) }">
    <component
      :is="item.action.type === 'Commit' ? GitCommitHorizontalIcon : UploadIcon"
      :size="16"
      class="flex-none mt-2 text-muted"
    />
    <div class="flex-1 min-w-0">
      <div class="[overflow-wrap:anywhere]">{{ item.label }}</div>
      <slot />
    </div>
    <div v-if="$slots.actions" class="flex gap-5 flex-none"><slot name="actions" /></div>
  </article>
</template>
