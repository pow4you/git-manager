<script setup lang="ts">
// Backdrop, frame, header and footer shared by the smaller dialogs. Escape and a click on the
// backdrop close it unless it is busy.
import { useEscapeLayer } from "../layers";

const props = defineProps<{ title: string; busy?: boolean; error?: string | null; width?: number }>();
const emit = defineEmits<{ close: [] }>();

useEscapeLayer(() => !props.busy && emit("close"));
</script>

<template>
  <div class="backdrop" @mousedown.self="!busy && emit('close')">
    <div class="dialog" role="dialog" :aria-label="title" :style="width ? { width: `min(${width}px, 94vw)` } : undefined">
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
  width: min(480px, 94vw);
  max-height: 88vh;
  background: var(--bg);
  color: var(--text);
  border: 1px solid var(--border);
  border-radius: 10px;
  box-shadow: var(--shadow-dialog);
}

header {
  padding: 16px 20px 4px;
}

h2 {
  margin: 0 0 6px;
  font-size: 16px;
  overflow-wrap: anywhere;
}

.body {
  overflow: auto;
  padding: 4px 20px 12px;
}

.body :deep(p) {
  margin: 0 0 8px;
}

.body :deep(.field) {
  display: flex;
  flex-direction: column;
  gap: 4px;
  margin-bottom: 10px;
}

.body :deep(input[type="text"]),
.body :deep(select) {
  font: inherit;
  color: inherit;
  background: var(--bg);
  border: 1px solid var(--border);
  border-radius: var(--radius);
  padding: 5px 8px;
  user-select: text;
}

.body :deep(.check) {
  display: flex;
  align-items: center;
  gap: 6px;
}

.body :deep(.hint) {
  font-size: 12px;
}

.body :deep(.problem) {
  font-size: 12px;
  color: var(--danger);
}

.body :deep(.warning) {
  padding: 8px 12px;
  border-radius: var(--radius);
  background: var(--diff-del);
}

.body :deep(.command) {
  margin: 8px 0 0;
  font-family: var(--mono);
  font-size: 12px;
  color: var(--text-muted);
  overflow-wrap: anywhere;
}

.error {
  color: var(--danger);
  margin: 0;
  padding: 0 20px 8px;
  white-space: pre-wrap;
  user-select: text;
}

footer {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 12px 20px;
  border-top: 1px solid var(--border);
}

.spacer {
  flex: 1;
}

.small {
  font-size: 12px;
}
</style>
