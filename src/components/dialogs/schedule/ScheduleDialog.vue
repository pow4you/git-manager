<script setup lang="ts">
// Box: schedule a push, a drip-feed of commits, or a commit: what happens, when (and for a
// drip-feed how far apart, with the plan), and Queue.
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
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
      <h2>{{ s.title }}</h2>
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
  gap: 0.625rem;
  min-height: 0;
  padding: 1.125rem 1.25rem 0.875rem;
}

h2 {
  margin: 0;
  font-size: 1rem;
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
  padding: 0.1875rem 0.375rem;
}

.error {
  color: var(--danger);
  white-space: pre-wrap;
}

footer {
  display: flex;
  justify-content: flex-end;
  gap: 0.5rem;
  margin-top: 0.25rem;
}
</style>
