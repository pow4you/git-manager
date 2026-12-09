<script setup lang="ts">
// Backdrop, frame, header and footer shared by the smaller dialogs. Escape and a click on the
// backdrop close it unless it is busy.
import { useEscapeLayer } from "../layers";

/** `width` is in rem; the dialog never gets wider than 94vw. */
const props = defineProps<{ title: string; busy?: boolean; error?: string | null; width?: number }>();
const emit = defineEmits<{ close: [] }>();

useEscapeLayer(() => !props.busy && emit("close"));
</script>

<template>
  <div class="backdrop" @mousedown.self="!busy && emit('close')">
    <div class="dialog" role="dialog" :aria-label="title" :style="width ? { width: `min(${width}rem, 94vw)` } : undefined">
      <header>
        <h2>{{ title }}</h2>
      </header>
      <div class="body">
        <slot />
      </div>
      <p v-if="error" class="error">{{ error }}</p>
      <footer>
        <span class="spacer muted small"><slot name="note" /></span>
        <slot name="footer" />
      </footer>
    </div>
  </div>
</template>

<style scoped>
.backdrop {
  position: fixed;
  inset: 0;
  z-index: 50;
  display: grid;
  place-items: center;
  background: var(--backdrop);
}

.dialog {
  display: flex;
  flex-direction: column;
  width: min(30rem, 94vw);
  max-height: 88vh;
  background: var(--bg);
  color: var(--text);
  border: 0.0625rem solid var(--border);
  border-radius: 0.625rem;
  box-shadow: var(--shadow-dialog);
}

header {
  padding: 1rem 1.25rem 0.25rem;
}

h2 {
  margin: 0 0 0.375rem;
  font-size: 1rem;
  overflow-wrap: anywhere;
}

.body {
  overflow: auto;
  padding: 0.25rem 1.25rem 0.75rem;
}

.body :deep(p) {
  margin: 0 0 0.5rem;
}

.body :deep(.field) {
  display: flex;
  flex-direction: column;
  gap: 0.25rem;
  margin-bottom: 0.625rem;
}

.body :deep(input[type="text"]),
.body :deep(select) {
  font: inherit;
  color: inherit;
  background: var(--bg);
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
  padding: 0.3125rem 0.5rem;
  user-select: text;
}

.body :deep(.check) {
  display: flex;
  align-items: center;
  gap: 0.375rem;
}

.body :deep(.hint) {
  font-size: 0.75rem;
}

.body :deep(.problem) {
  font-size: 0.75rem;
  color: var(--danger);
}

.body :deep(.warning) {
  padding: 0.5rem 0.75rem;
  border-radius: var(--radius);
  background: var(--diff-del);
}

.body :deep(.command) {
  margin: 0.5rem 0 0;
  font-family: var(--mono);
  font-size: 0.75rem;
  color: var(--text-muted);
  overflow-wrap: anywhere;
}

.error {
  color: var(--danger);
  margin: 0;
  padding: 0 1.25rem 0.5rem;
  white-space: pre-wrap;
  user-select: text;
}

footer {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  padding: 0.75rem 1.25rem;
  border-top: 0.0625rem solid var(--border);
}

.spacer {
  flex: 1;
}

.small {
  font-size: 0.75rem;
}
</style>
