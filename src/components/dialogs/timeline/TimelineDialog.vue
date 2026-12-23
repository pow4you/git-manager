<script setup lang="ts">
// Box: the timeline: every moment of the repository with what it was like then, and the list of
// everything that can come back. Whatever is brought back closes it, so the result is in view.
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import Button from "@/components/ui/Button.vue";
import DialogShell from "@/components/ui/dialog/DialogShell.vue";
import DialogCheck from "../shared/DialogCheck.vue";
import ComebackList from "./ComebackList.vue";
import PointDetails from "./PointDetails.vue";
import PointList from "./PointList.vue";
import { provideTimeline } from "./timeline";

const props = defineProps<{ request: DialogRequest<"timeline"> }>();
const d = provideTimeline(props.request);
</script>

<template>
  <DialogShell :title="t('dialogs.timeline.title')" :error="d.error" :width="68" @close="d.close">
    <div class="flex gap-5 mb-8" role="tablist">
      <Button
        v-for="k in (['moments', 'back'] as const)"
        :key="k"
        variant="tab"
        type="button"
        role="tab"
        :active="d.tab === k"
        :aria-selected="d.tab === k"
        @click="d.tab = k"
      >
        {{ t(`dialogs.timeline.tabs.${k}`) }}
      </Button>
    </div>
    <div v-if="d.tab === 'moments'" class="grid grid-cols-[21rem_1fr] gap-13 h-[60vh]">
      <PointList />
      <PointDetails />
    </div>
    <ComebackList v-else class="h-[60vh]" />
    <template #note>
      <DialogCheck
        v-if="d.tab === 'moments'"
        :model-value="!!d.timeline?.untracked"
        :disabled="!d.timeline"
        :title="t('dialogs.timeline.untrackedTitle')"
        @update:model-value="d.setUntracked(!!$event)"
      >
        {{ t("dialogs.timeline.untracked") }}
      </DialogCheck>
      <DialogCheck v-else-if="d.hidden" v-model="d.replaced">{{ t("dialogs.timeline.replaced", d.hidden) }}</DialogCheck>
    </template>
    <template #footer><Button variant="primary" @click="d.close">{{ t("common.done") }}</Button></template>
  </DialogShell>
</template>
