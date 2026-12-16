<script setup lang="ts">
// Box: spread commit dates: what it does, the window, the commits with their dates now and new,
// what stands in the way, and Apply.
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import DialogFooter from "@/components/ui/dialog/DialogFooter.vue";
import DialogFrame from "@/components/ui/dialog/DialogFrame.vue";
import DialogHeader from "@/components/ui/dialog/DialogHeader.vue";
import CancelButton from "../shared/CancelButton.vue";
import SpreadFields from "../shared/SpreadFields.vue";
import RedateApply from "./RedateApply.vue";
import RedateProblems from "./RedateProblems.vue";
import RedateTable from "./RedateTable.vue";
import { provideRedate } from "./redate";

const props = defineProps<{ request: DialogRequest<"redate"> }>();
const r = provideRedate(props.request);
</script>

<template>
  <DialogFrame :label="t('dialogs.redate.aria')" :busy="r.busy" :width="51.25" :vw="96" :vh="90" @close="r.close">
    <DialogHeader class="head" :title="t('dialogs.redate.title', { branch: r.branch })">
      <p class="muted">{{ t(r.source?.checkedOut ? "dialogs.redate.explainedCheckedOut" : "dialogs.redate.explained") }}</p>
    </DialogHeader>
    <SpreadFields v-model="r.win" class="window" :disabled="r.busy" />
    <div v-if="r.loading" class="loading muted">{{ t("dialogs.redate.reading") }}</div>
    <RedateTable v-else-if="r.source?.commits.length" />
    <RedateProblems />
    <DialogFooter class="foot">
      <template #note>{{ t("dialogs.redate.note") }}</template>
      <CancelButton :busy="r.busy" @click="r.close" />
      <RedateApply />
    </DialogFooter>
  </DialogFrame>
</template>

<style scoped>
.head {
  padding-bottom: var(--s8);
}

.head :deep(h2) {
  margin-bottom: var(--s5);
}

.window {
  padding: var(--s5) var(--s21) var(--s8);
}

.loading {
  padding: var(--s13) var(--s21);
}

.foot {
  margin-top: var(--s8);
}
</style>
