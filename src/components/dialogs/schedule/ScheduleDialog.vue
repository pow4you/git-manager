<script setup lang="ts">
// Box: schedule a push, a drip-feed of commits, or commits: what will be queued (for commits,
// their messages, and their branches when there are several), when it runs (when the drip-feed starts), and for a drip-feed how far apart
// (a fixed interval in minutes or hours, or one commit a day, weekends skipped or not) with each
// unpushed commit and the time it is pushed (with a warning to override when one failed its check);
// and Queue.
import { ClockIcon } from "@lucide/vue";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import { formatWhen, shortSha } from "@/format";
import { DialogTitle } from "reka-ui";
import Button from "@/components/ui/Button.vue";
import Select from "@/components/ui/Select.vue";
import SelectOption from "@/components/ui/SelectOption.vue";
import DialogFrame from "@/components/ui/dialog/DialogFrame.vue";
import CancelButton from "../shared/CancelButton.vue";
import ChoiceLabel from "../shared/ChoiceLabel.vue";
import { provideSchedule } from "./schedule";
import DialogCheck from "../shared/DialogCheck.vue";
import WarningNote from "../shared/WarningNote.vue";
import OutgoingNotes from "../shared/OutgoingNotes.vue";
import ScheduleRow from "./ScheduleRow.vue";
import Skeleton from "@/components/ui/Skeleton.vue";

const props = defineProps<{ request: DialogRequest<"schedule"> }>();
const s = provideSchedule(props.request);

/** The look of every control in this dialog. */
const INPUT = "py-3 px-5 font-[family-name:inherit] text-[length:inherit] leading-[inherit] text-inherit bg-bg border border-border rounded-8";
const CELL = "py-5 px-8 border-b border-border";
</script>

<template>
  <DialogFrame :label="s.title" :busy="s.busy" :error="s.error" :width="s.mode === 'drip' ? 40 : 30" :vh="90" @close="s.close">
    <form class="flex flex-col gap-8 min-h-0 pt-21 px-21 pb-13" @submit.prevent="s.queue">
      <DialogTitle as="h2" class="m-0 text-16">{{ s.title }}</DialogTitle>
      <p v-if="s.mode === 'push'" class="m-0 text-muted">{{ t("dialogs.schedule.pushExplained", { branch: s.branch }) }}</p>
      <i18n-t v-else-if="s.mode === 'drip'" keypath="dialogs.schedule.dripExplained" tag="p" class="m-0 text-muted">
        <template #command><span class="font-mono text-12">git push &lt;remote&gt; &lt;commit&gt;:{{ s.branch }}</span></template>
        <template #branch>{{ s.branch }}</template>
      </i18n-t>
      <template v-else>
        <p class="m-0 text-muted">{{ t("dialogs.schedule.commitExplained") }}</p>
        <p v-if="s.leaving.length" class="m-0 text-muted">{{ t("dialogs.schedule.leaveExplained", { branch: s.leaving.join(", ") }) }}</p>
        <div class="flex flex-col gap-5 max-h-[12.5rem] overflow-auto">
          <blockquote v-for="(c, i) in s.commits" :key="i" class="m-0 py-5 px-8 border-l-[0.1875rem] border-border bg-bg-subtle">
            <div v-if="s.onBranches.length > 1" class="text-12 text-muted">{{ c.branch }}</div>
            <div class="whitespace-pre-wrap">{{ c.message.trim() || t("dialogs.schedule.noSummary") }}</div>
          </blockquote>
        </div>
      </template>
      <ScheduleRow label :problem="s.wrong.start">
        <span class="min-w-[2.5rem]">{{ s.mode === "drip" ? t("dialogs.schedule.start") : t("dialogs.schedule.at") }}</span>
        <input v-model="s.start" type="datetime-local" :class="[INPUT, s.wrong.start && '!border-danger']" :aria-invalid="!!s.wrong.start || undefined" :disabled="s.busy" />
      </ScheduleRow>
      <p v-if="s.wrong.start" role="alert" class="m-0 text-danger">{{ s.wrong.start }}</p>
      <template v-if="s.mode === 'drip'">
        <ScheduleRow>
          <ChoiceLabel><input v-model="s.spacing" type="radio" value="interval" :class="INPUT" /> {{ t("dialogs.schedule.every") }}</ChoiceLabel>
          <input v-model.number="s.every" type="number" min="1" class="w-[4rem]" :class="INPUT" :disabled="s.spacing !== 'interval'" />
          <Select v-model="s.unit" :disabled="s.spacing !== 'interval'">
            <SelectOption value="minutes">{{ t("dialogs.schedule.minutes") }}</SelectOption>
            <SelectOption value="hours">{{ t("dialogs.schedule.hours") }}</SelectOption>
          </Select>
        </ScheduleRow>
        <ScheduleRow>
          <ChoiceLabel><input v-model="s.spacing" type="radio" value="daily" :class="INPUT" /> {{ t("dialogs.schedule.daily") }}</ChoiceLabel>
          <input v-model="s.dailyAt" type="time" :class="INPUT" :disabled="s.spacing !== 'daily'" />
          <ChoiceLabel>
            <input v-model="s.skipWeekends" type="checkbox" :class="INPUT" :disabled="s.spacing !== 'daily'" /> {{ t("dialogs.schedule.skipWeekends") }}
          </ChoiceLabel>
        </ScheduleRow>
        <Skeleton v-if="s.loading" :label="t('dialogs.schedule.reading')" shape="list" :n="4" />
        <div v-else-if="s.source?.commits.length" class="min-h-0 overflow-auto max-h-[17.5rem] border border-border rounded-8">
          <table class="w-full border-collapse text-12">
            <thead>
              <tr>
                <th v-for="h in ['#', t('dialogs.schedule.commit'), t('dialogs.schedule.pushAt')]" :key="h" class="sticky top-0 text-left font-semibold bg-bg-subtle" :class="CELL">
                  {{ h }}
                </th>
              </tr>
            </thead>
            <tbody>
              <tr v-for="(c, i) in s.source?.commits ?? []" :key="c.hash">
                <td class="text-muted" :class="CELL">{{ i + 1 }}</td>
                <td class="max-w-[20rem] truncate" :class="CELL">
                  <span class="font-mono text-12 text-muted">{{ shortSha(c.hash) }}</span> {{ c.subject }}
                  <span v-if="s.failed(c.hash)" class="text-danger">{{ t("dialogs.schedule.failed") }}</span>
                </td>
                <td class="whitespace-nowrap" :class="CELL">{{ s.dues[i] ? formatWhen(s.dues[i]) : "" }}</td>
              </tr>
            </tbody>
          </table>
        </div>
        <WarningNote v-if="s.failing.length" class="mb-0">
          <p>{{ t("dialogs.schedule.failing", { subject: s.failing[0].subject }, s.failing.length) }}</p>
          <DialogCheck v-model="s.allowFailing" :disabled="s.busy">{{ t("dialogs.schedule.allowFailing") }}</DialogCheck>
        </WarningNote>
      </template>
      <OutgoingNotes v-if="s.mode !== 'commit'" class="min-h-0 overflow-auto" :outgoing="s.outgoing" />
      <p v-if="s.error" class="m-0 text-danger whitespace-pre-wrap">{{ s.error }}</p>
      <footer class="flex justify-end gap-8 mt-5">
        <CancelButton :busy="s.busy" @click="s.close" />
        <Button variant="primary" type="submit" :disabled="!s.canQueue">
          <ClockIcon :size="14" aria-hidden="true" />
          {{
            s.busy
              ? t("dialogs.schedule.queuing")
              : s.mode === "drip"
                ? t("dialogs.schedule.queueDrip", s.dues.length)
                : t("dialogs.schedule.queue")
          }}
        </Button>
      </footer>
    </form>
  </DialogFrame>
</template>
