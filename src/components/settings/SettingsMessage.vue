<script setup lang="ts">
// Element: how the last IDE test or scan went.
import { useSettingsFormStore } from "@/stores/settingsForm";

const form = useSettingsFormStore();
</script>

<template>
  <p v-if="form.message" class="message" :class="{ error: form.message.error }">{{ form.message.text }}</p>
</template>

<style scoped>
.message {
  padding: var(--s5) var(--s8);
  border-radius: var(--radius);
  background: var(--diff-add);
  user-select: text;
}

.message.error {
  color: var(--danger);
  background: var(--diff-del);
}
</style>
