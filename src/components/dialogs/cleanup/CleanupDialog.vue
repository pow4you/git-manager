<script setup lang="ts">
// Box: clean up branches: what is offered and why, then the choice; after deleting, what happened.
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import DialogError from "@/components/ui/dialog/DialogError.vue";
import DialogFooter from "@/components/ui/dialog/DialogFooter.vue";
import DialogFrame from "@/components/ui/dialog/DialogFrame.vue";
import DialogHeader from "@/components/ui/dialog/DialogHeader.vue";
import CancelButton from "../shared/CancelButton.vue";
import CleanupChoice from "./CleanupChoice.vue";
import CleanupExplained from "./CleanupExplained.vue";
import CleanupResult from "./CleanupResult.vue";
import { provideCleanup } from "./cleanup";
import DeleteButton from "./DeleteButton.vue";

const props = defineProps<{ request: DialogRequest<"cleanup"> }>();
const c = provideCleanup(props.request);
</script>

<template>
  <DialogFrame :label="t('dialogs.cleanup.title')" :busy="c.busy" :width="40" :vw="92" :vh="86" @close="c.close">
    <DialogHeader class="head" :title="t('dialogs.cleanup.title')"><CleanupExplained /></DialogHeader>
    <div class="body">
      <CleanupResult v-if="c.outcomes" />
      <CleanupChoice v-else />
    </div>
    <DialogError :error="c.error" />
    <DialogFooter>
      <button v-if="c.outcomes" class="primary" :disabled="c.busy" @click="c.close">{{ t("common.done") }}</button>
      <template v-else>
        <CancelButton :busy="c.busy" @click="c.close" />
        <DeleteButton />
      </template>
    </DialogFooter>
  </DialogFrame>
</template>

<style scoped>
.head {
  padding-bottom: var(--s8);
}

.body {
  flex: 1;
  overflow: auto;
  padding: var(--s5) var(--s21) var(--s13);
}
</style>
