<script setup lang="ts">
// Box: above a comparison: how to compare the two versions. Without room
// for both next to each other, the switch has Before and After on their own instead.
import { computed } from "vue";
import type { Compared } from "@/composables/useStage";
import { useStage } from "@/composables/useStage";
import { t } from "@/i18n";
import SwitchTabs from "@/components/ui/SwitchTabs.vue";

const stage = useStage();
const options = computed(() => [
  ...(stage.narrow
    ? [{ value: "old" as Compared, label: t("media.before") }, { value: "new" as Compared, label: t("media.after") }]
    : [{ value: "side" as Compared, label: t("media.mode.side") }]),
  { value: "swipe" as Compared, label: t("media.mode.swipe") },
  { value: "difference" as Compared, label: t("media.mode.difference") },
]);
</script>

<template>
  <SwitchTabs v-model="stage.choice" class="self-start" :label="t('media.mode.label')" :options="options" />
</template>
