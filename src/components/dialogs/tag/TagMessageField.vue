<script setup lang="ts">
// Box: whether the tag is annotated (with a message, who made it and when) and the message, which
// follows the name until typed in.
import { computed } from "vue";
import { t } from "@/i18n";
import DialogCheck from "../shared/DialogCheck.vue";
import DialogTextarea from "../shared/DialogTextarea.vue";
import { useTag } from "./tag";

const tag = useTag();
const message = computed({ get: () => tag.message, set: (v: string) => tag.editMessage(v) });
</script>

<template>
  <div class="message-field">
    <DialogCheck v-model="tag.annotated" :disabled="tag.busy">{{ t("dialogs.tag.annotated") }}</DialogCheck>
    <DialogTextarea v-if="tag.annotated" v-model="message" rows="3" :disabled="tag.busy" :aria-label="t('dialogs.tag.message')" />
  </div>
</template>

<style scoped>
.message-field {
  display: flex;
  flex-direction: column;
  gap: var(--s5);
  margin-bottom: var(--s8);
}
</style>
