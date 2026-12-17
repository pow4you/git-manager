<script setup lang="ts">
// Element: what went wrong in a dialog, above its buttons. `small` when the title already says
// what failed and this is the detail. Long paths wrap instead of scrolling sideways.
defineProps<{ error?: string | null; small?: boolean }>();
</script>

<template>
  <p
    v-if="error"
    role="alert"
    class="m-0 pt-0 px-21 pb-8 text-danger whitespace-pre-wrap [overflow-wrap:anywhere] select-text"
    :class="small && 'text-12'"
  >{{ error }}</p>
</template>
