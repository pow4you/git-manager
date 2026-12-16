<script setup lang="ts">
// Element: one thing a clone lacks ("History since 2025-12-14") and the button that gets it.
import Button from "@/components/ui/Button.vue";

defineProps<{ text: string; action: string; title?: string }>();
const emit = defineEmits<{ run: [] }>();
</script>

<template>
  <div class="flex items-center gap-5 min-h-row pr-8 pl-13">
    <span class="flex-1 min-w-0 truncate" :title="title || text">{{ text }}</span>
    <Button type="button" variant="quiet" class="shrink-0 text-12" @click="emit('run')">{{ action }}</Button>
  </div>
</template>
