<script setup lang="ts">
// Box: a commit's number, Commit earlier and later, its staggered date, its branch (or a new
// branch named after it), and Suggest (once the message was edited) and Remove (while it is
// empty).
import { computed } from "vue";
import { t } from "@/i18n";
import { formatWhen } from "@/format";
import Select from "@/components/ui/Select.vue";
import SelectOption from "@/components/ui/SelectOption.vue";
import MiniButton from "./MiniButton.vue";
import { type Group, useReview } from "./review";
import ShiftButton from "./ShiftButton.vue";

const props = defineProps<{ group: Group }>();
const r = useReview();
const time = computed(() => r.timeOf(props.group));
</script>

<template>
  <div class="col-head flex items-center gap-2">
    <span class="min-w-[1.125rem] font-semibold text-muted">{{ r.numberOf(group) }}</span>
    <ShiftButton :group="group" :by="-1" />
    <ShiftButton :group="group" :by="1" />
    <span v-if="time" class="ml-5 text-10 text-muted whitespace-nowrap" :title="t('dialogs.review.dateTitle')">{{ formatWhen(time) }}</span>
    <span class="flex-1" />
    <!-- Shows the group's lane; setLane moves it (or asks for a new branch first). -->
    <Select
      v-if="!r.splitting && r.branch"
      class="max-w-[12.5rem] py-px px-5 text-10"
      :model-value="String(group.lane)"
      :disabled="r.busy"
      :title="t('dialogs.review.laneTitle')"
      @update:model-value="(v: string) => void r.setLane(props.group, v)"
    >
      <SelectOption v-for="l in r.shownLanes" :key="l.id" :value="String(l.id)">{{ l.branch }}</SelectOption>
      <SelectOption value="new">{{ t("dialogs.review.newBranch") }}</SelectOption>
    </Select>
    <MiniButton v-if="!group.auto" :title="t('dialogs.review.suggestTitle')" @click="r.resetMessage(group)">
      {{ t("dialogs.review.suggest") }}
    </MiniButton>
    <MiniButton v-if="!group.cards.length" :title="t('dialogs.review.removeTitle')" @click="r.removeGroup(group.id)">
      {{ t("dialogs.review.remove") }}
    </MiniButton>
  </div>
</template>
