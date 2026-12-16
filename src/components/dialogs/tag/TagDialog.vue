<script setup lang="ts">
// Box: tag a commit: name, message (annotated by default), and pushing it right away.
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import DialogShell from "@/components/ui/dialog/DialogShell.vue";
import CancelButton from "../shared/CancelButton.vue";
import CommandLine from "../shared/CommandLine.vue";
import DialogCheck from "../shared/DialogCheck.vue";
import { provideTag } from "./tag";
import TagMessageField from "./TagMessageField.vue";
import TagNameField from "./TagNameField.vue";

const props = defineProps<{ request: DialogRequest<"tag"> }>();
const tag = provideTag(props.request);
</script>

<template>
  <DialogShell :title="t('dialogs.tag.title')" :busy="tag.busy" :error="tag.error" @close="tag.close">
    <form id="tag-form" @submit.prevent="tag.submit">
      <p class="muted">{{ t("dialogs.tag.explained", { commit: tag.label }) }}</p>
      <TagNameField />
      <TagMessageField />
      <DialogCheck v-if="tag.pushTo" v-model="tag.push" :disabled="tag.busy">
        {{ t("dialogs.tag.push", { remote: tag.pushTo }) }}
      </DialogCheck>
      <CommandLine class="command">{{ tag.command }}</CommandLine>
    </form>
    <template #footer>
      <CancelButton :busy="tag.busy" @click="tag.close" />
      <button class="primary" type="submit" form="tag-form" :disabled="tag.busy || tag.blocked">{{ t("dialogs.tag.submit") }}</button>
    </template>
  </DialogShell>
</template>

<style scoped>
.command {
  white-space: pre-line;
}
</style>
