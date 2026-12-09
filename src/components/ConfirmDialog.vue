<script setup lang="ts">
// A yes-or-no question before an action: what happens, an optional warning, the git command.
import DialogShell from "./DialogShell.vue";

defineProps<{
  title: string;
  message: string;
  warning?: string;
  command?: string;
  confirmLabel: string;
  danger?: boolean;
  note?: string;
}>();
const emit = defineEmits<{ confirm: []; close: [] }>();
</script>

<template>
  <DialogShell :title="title" @close="emit('close')">
    <p>{{ message }}</p>
    <p v-if="warning" class="warning">{{ warning }}</p>
    <p v-if="command" class="command">{{ command }}</p>
    <template #note>{{ note }}</template>
    <template #footer>
      <button @click="emit('close')">Cancel</button>
      <button class="primary" :class="{ danger }" autofocus @click="emit('confirm')">{{ confirmLabel }}</button>
    </template>
  </DialogShell>
</template>
