<script setup lang="ts">
// Element: what went wrong in a dialog, above its buttons. `small` when the title already says
// what failed and this is the detail. In short, with the rest under Details. A lock file
// left behind comes with Remove lock file.
import RemoveLockButton from "@/components/ui/RemoveLockButton.vue";
import ErrorMessage from "@/components/ui/ErrorMessage.vue";

defineProps<{ error?: string | null; small?: boolean }>();
</script>

<template>
  <div v-if="error" role="alert" class="flex flex-col items-start gap-5 pt-0 px-21 pb-8">
    <ErrorMessage :error="error" :class="small && 'text-12'" />
    <RemoveLockButton :error="error" />
  </div>
</template>
