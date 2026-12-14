<script setup lang="ts">
// Box: a commit's number, Commit earlier and later, its staggered date, its branch, and Suggest
// (once the message was edited) and Remove (while it is empty).
import { computed } from "vue";
import { t } from "@/i18n";
import { formatWhen } from "@/when";
import LaneSelect from "./LaneSelect.vue";
import MiniButton from "./MiniButton.vue";
import { type Group, useReview } from "./review";
import ShiftButton from "./ShiftButton.vue";

const props = defineProps<{ group: Group }>();
const r = useReview();
const time = computed(() => r.timeOf(props.group));
</script>

<template>
  <div class="col-head">
    <span class="num">{{ r.numberOf(group) }}</span>
    <ShiftButton :group="group" :by="-1" />
    <ShiftButton :group="group" :by="1" />
    <span v-if="time" class="when" :title="t('dialogs.review.dateTitle')">{{ formatWhen(time) }}</span>
    <span class="spacer" />
    <LaneSelect v-if="!r.splitting && r.branch" :group="group" />
    <MiniButton v-if="!group.auto" :title="t('dialogs.review.suggestTitle')" @click="r.resetMessage(group)">
      {{ t("dialogs.review.suggest") }}
    </MiniButton>
    <MiniButton v-if="!group.cards.length" :title="t('dialogs.review.removeTitle')" @click="r.removeGroup(group.id)">
      {{ t("dialogs.review.remove") }}
    </MiniButton>
  </div>
</template>

<style scoped>
.col-head {
  display: flex;
  align-items: center;
  gap: var(--s2);
}

.num {
  min-width: 1.125rem;
  font-weight: 600;
  color: var(--text-muted);
}

.when {
  margin-left: var(--s5);
  font-size: var(--fs-xs);
  color: var(--text-muted);
  white-space: nowrap;
}

.spacer {
  flex: 1;
}
</style>
