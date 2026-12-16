<script setup lang="ts">
// Element: a small "+" button, as in section headers. Clicks fall through to the caller.
import { PlusIcon } from "lucide-vue-next";
import Button from "./Button.vue";

defineProps<{ title: string; label: string; disabled?: boolean }>();
</script>

<template>
  <Button variant="quiet" icon class="add size-21 -mr-5 text-muted hover:enabled:text-accent" :disabled="disabled" :title="title" :aria-label="label">
    <PlusIcon :size="13" aria-hidden="true" />
  </Button>
</template>
