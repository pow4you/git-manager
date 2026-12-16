<script setup lang="ts">
// Box: schedule a push, a drip-feed of commits, or a commit: what happens, when (and for a
// drip-feed how far apart, with the plan), and Queue.
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import { DialogTitle } from "reka-ui";
import DialogFrame from "@/components/ui/dialog/DialogFrame.vue";
import CancelButton from "../shared/CancelButton.vue";
import DailyRow from "./DailyRow.vue";
import DripPlan from "./DripPlan.vue";
import IntervalRow from "./IntervalRow.vue";
import QueueSubmit from "./QueueSubmit.vue";
import { provideSchedule } from "./schedule";
import ScheduleExplained from "./ScheduleExplained.vue";
import StartRow from "./StartRow.vue";

const props = defineProps<{ request: DialogRequest<"schedule"> }>();
const s = provideSchedule(props.request);
</script>

<template>
  <DialogFrame :label="s.title" :busy="s.busy" :width="s.mode === 'drip' ? 40 : 30" :vh="90" @close="s.close">
    <form class="sheet" :class="s.mode" @submit.prevent="s.queue">
      <DialogTitle as="h2">{{ s.title }}</DialogTitle>
      <ScheduleExplained />
      <StartRow />
      <p v-if="s.tooEarly" class="error">{{ t("dialogs.schedule.tooEarly") }}</p>
      <template v-if="s.mode === 'drip'">
        <IntervalRow />
        <DailyRow />
        <p v-if="s.loading" class="muted">{{ t("dialogs.schedule.reading") }}</p>
        <DripPlan v-else-if="s.source?.commits.length" />
      </template>
      <p v-if="s.error" class="error">{{ s.error }}</p>
      <footer>
        <CancelButton :busy="s.busy" @click="s.close" />
        <QueueSubmit />
      </footer>
    </form>
  </DialogFrame>
</template>

<style scoped>
.sheet {
  display: flex;
  flex-direction: column;
  gap: var(--s8);
  min-height: 0;
  padding: var(--s21) var(--s21) var(--s13);
}

h2 {
  margin: 0;
  font-size: var(--fs-md);
}

.sheet :deep(p) {
  margin: 0;
}

/* The look of every control in this dialog. */
.sheet :deep(input),
.sheet :deep(select) {
  font: inherit;
  color: inherit;
  background: var(--bg);
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
  padding: var(--s3) var(--s5);
}

.error {
  color: var(--danger);
  white-space: pre-wrap;
}

footer {
  display: flex;
  justify-content: flex-end;
  gap: var(--s8);
  margin-top: var(--s5);
}
</style>
