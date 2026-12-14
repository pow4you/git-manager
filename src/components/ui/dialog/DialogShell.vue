<script setup lang="ts">
// Box: the usual dialog: frame, title (and the `head` slot under it), a padded body (slot), the
// error, and the footer with a note (slot `note`) and buttons (slot `footer`). Escape and a click
// on the backdrop close it unless it is busy.
import DialogError from "./DialogError.vue";
import DialogFooter from "./DialogFooter.vue";
import DialogFrame from "./DialogFrame.vue";
import DialogHeader from "./DialogHeader.vue";

defineProps<{
  title: string;
  /** For screen readers, when it says more than the title. */
  label?: string;
  busy?: boolean;
  error?: string | null;
  /** In rem; the dialog never gets wider than 94vw. */
  width?: number;
}>();
const emit = defineEmits<{ close: [] }>();
</script>

<template>
  <DialogFrame :label="label ?? title" :busy="busy" :width="width" @close="emit('close')">
    <DialogHeader :title="title"><slot name="head" /></DialogHeader>
    <div class="body">
      <slot />
    </div>
    <DialogError :error="error" />
    <DialogFooter>
      <template #note><slot name="note" /></template>
      <slot name="footer" />
    </DialogFooter>
  </DialogFrame>
</template>

<style scoped>
.body {
  overflow: auto;
  padding: var(--s5) var(--s21) var(--s13);
}

/* Paragraphs in the body; a part with its own margin keeps it. */
:where(.body) :deep(p) {
  margin: 0 0 var(--s8);
}
</style>
