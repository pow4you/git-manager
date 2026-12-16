<script setup lang="ts">
// Element: a small square button holding an icon (the slot); its title is also its label. Clicks
// fall through to the caller. Muted until hovered, for rows and headers.
import Button from "./Button.vue";

defineProps<{ title: string; disabled?: boolean }>();
</script>

<template>
  <Button variant="quiet" icon class="icon-button size-21 text-muted hover:enabled:text-fg" :title="title" :aria-label="title" :disabled="disabled">
    <slot />
  </Button>
</template>
