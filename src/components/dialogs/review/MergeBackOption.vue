<script setup lang="ts">
// Box: merging the new branches back, and what happens to your files.
import { t } from "@/i18n";
import OptionsRow from "./OptionsRow.vue";
import ReviewCheck from "./ReviewCheck.vue";
import { useReview } from "./review";

const r = useReview();
</script>

<template>
  <OptionsRow>
    <ReviewCheck v-if="r.newLanes.length" v-model="r.mergeBack" :disabled="r.busy">
      {{
        r.newLanes.length === 1
          ? t("dialogs.review.mergeBackOne", { name: r.newLanes[0].branch, branch: r.branch ?? "" })
          : t("dialogs.review.mergeBackMany", { branch: r.branch ?? "" })
      }}
    </ReviewCheck>
    <span class="muted small">{{ r.leaveNote }}</span>
  </OptionsRow>
</template>

<style scoped>
.small {
  font-size: var(--fs-sm);
}
</style>
