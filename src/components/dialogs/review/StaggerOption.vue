<script setup lang="ts">
// Box: the window the commit dates are spread over, and the dates that gives.
import SpreadFields from "../shared/SpreadFields.vue";
import OptionsRow from "./OptionsRow.vue";
import { useReview } from "./review";

const r = useReview();
</script>

<template>
  <OptionsRow>
    <SpreadFields v-model="r.win" :disabled="r.busy" />
    <span class="small" :class="r.staggerError ? 'bad' : 'muted'">{{ r.staggerError ?? r.staggerSummary }}</span>
  </OptionsRow>
</template>

<style scoped>
.small {
  font-size: 0.75rem;
}

.bad {
  color: var(--danger);
}
</style>
