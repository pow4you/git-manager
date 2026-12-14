<script setup lang="ts">
// Box: resplit a branch: where the new branches start, the board, what happens to the branch
// itself, and Create.
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import DialogError from "@/components/ui/dialog/DialogError.vue";
import DialogFooter from "@/components/ui/dialog/DialogFooter.vue";
import DialogFrame from "@/components/ui/dialog/DialogFrame.vue";
import DialogHeader from "@/components/ui/dialog/DialogHeader.vue";
import CancelButton from "../shared/CancelButton.vue";
import BaseLine from "./BaseLine.vue";
import ResplitBoard from "./ResplitBoard.vue";
import CreateButton from "./CreateButton.vue";
import { provideResplit } from "./resplit";
import ResplitOptions from "./ResplitOptions.vue";

const props = defineProps<{ request: DialogRequest<"resplit"> }>();
const r = provideResplit(props.request);
</script>

<template>
  <DialogFrame :label="t('dialogs.resplit.aria')" :busy="r.busy" :width="68.75" :height="40" :vw="96" :vh="90" @close="r.close">
    <DialogHeader class="head" :title="t('dialogs.resplit.title', { branch: r.branch })"><BaseLine /></DialogHeader>
    <div v-if="r.loading" class="loading muted">{{ t("dialogs.resplit.loading") }}</div>
    <ResplitBoard v-else-if="r.source" />
    <DialogError :error="r.error" />
    <DialogFooter>
      <template #start><ResplitOptions /></template>
      <template #note>{{ r.checking ? t("dialogs.resplit.checking") : t("common.undoNote") }}</template>
      <CancelButton :busy="r.busy" @click="r.close" />
      <CreateButton />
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

.loading {
  padding: var(--s13) var(--s21);
}
</style>
