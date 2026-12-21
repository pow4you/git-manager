<script setup lang="ts">
// Element: what went wrong in a dialog, above its buttons. `small` when the title already says
// what failed and this is the detail. Long paths wrap instead of scrolling sideways. A lock file
// left behind comes with Remove lock file.
import RemoveLockButton from "@/components/ui/RemoveLockButton.vue";
import { shownError } from "@/format";

defineProps<{ error?: string | null; small?: boolean }>();
</script>

<template>
  <div v-if="error" role="alert" class="flex flex-col items-start gap-5 pt-0 px-21 pb-8">
    <p
      class="m-0 text-danger whitespace-pre-wrap [overflow-wrap:anywhere] select-text"
      :class="small && 'text-12'"
    >{{ shownError(error) }}</p>
    <RemoveLockButton :error="error" />
  </div>
</template>
