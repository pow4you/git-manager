<script setup lang="ts">
// Box: open a pull request (GitLab: merge request) for a branch: into which base, what it brings, title, description
// and draft. Pushes the branch first when the remote does not have all of it.
import { t } from "@/i18n";
import { useGithubStore } from "@/stores/github";
import type { DialogRequest } from "@/stores/dialogs";
import DialogShell from "@/components/ui/dialog/DialogShell.vue";
import CancelButton from "../shared/CancelButton.vue";
import DialogCheck from "../shared/DialogCheck.vue";
import DialogField from "../shared/DialogField.vue";
import DialogInput from "../shared/DialogInput.vue";
import DialogTextarea from "../shared/DialogTextarea.vue";
import { provideCreatePr } from "./createPr";
import PrBaseLine from "./PrBaseLine.vue";
import PrStatus from "./PrStatus.vue";

const props = defineProps<{ request: DialogRequest<"createPr"> }>();
const pr = provideCreatePr(props.request);
const github = useGithubStore();
</script>

<template>
  <DialogShell
    :title="t('dialogs.createPr.title', { branch: pr.branch, ...github.words })"
    :label="t('dialogs.createPr.aria', { ...github.words })"
    :busy="pr.busy"
    :error="pr.error"
    :width="37.5"
    @close="pr.close"
  >
    <template #head><PrBaseLine /></template>
    <PrStatus />
    <template v-if="!pr.loading && pr.draft">
      <DialogField class="spaced" :label="t('dialogs.createPr.titleField')">
        <DialogInput v-model="pr.title" :disabled="pr.busy" @input="pr.touched = true" />
      </DialogField>
      <DialogField class="spaced" :label="t('dialogs.createPr.description')">
        <DialogTextarea v-model="pr.body" rows="6" :disabled="pr.busy" @input="pr.touched = true" />
      </DialogField>
      <DialogCheck v-model="pr.asDraft" class="spaced" :disabled="pr.busy">{{ t("dialogs.createPr.asDraft") }}</DialogCheck>
    </template>
    <template #note>{{ pr.step }}</template>
    <template #footer>
      <CancelButton :busy="pr.busy" @click="pr.close" />
      <button class="primary" :disabled="!pr.canCreate" @click="pr.submit">
        {{ pr.needsPush ? t("dialogs.createPr.pushAndCreate", { ...github.words }) : t("dialogs.createPr.create", { ...github.words }) }}
      </button>
    </template>
  </DialogShell>
</template>

<style scoped>
.spaced {
  margin: var(--s8) 0 0;
}
</style>
