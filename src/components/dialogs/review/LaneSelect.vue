<script setup lang="ts">
// Element: the branch a commit goes on, or a new branch named after it.
import { t } from "@/i18n";
import Select from "@/components/ui/Select.vue";
import SelectOption from "@/components/ui/SelectOption.vue";
import { type Group, useReview } from "./review";

const props = defineProps<{ group: Group }>();
const r = useReview();
</script>

<template>
  <!-- Shows the group's lane; setLane moves it (or asks for a new branch first). -->
  <Select
    class="max-w-[12.5rem] py-px px-5 text-10"
    :model-value="String(group.lane)"
    :disabled="r.busy"
    :title="t('dialogs.review.laneTitle')"
    @update:model-value="(v: string) => void r.setLane(props.group, v)"
  >
    <SelectOption v-for="l in r.shownLanes" :key="l.id" :value="String(l.id)">{{ l.branch }}</SelectOption>
    <SelectOption value="new">{{ t("dialogs.review.newBranch") }}</SelectOption>
  </Select>
</template>
