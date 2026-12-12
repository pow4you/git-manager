<script setup lang="ts">
// Element: why the commit goes to another branch than the checked-out one.
import { useCommitPlanStore } from "@/stores/commitPlan";

const plan = useCommitPlanStore();
</script>

<template>
  <p v-if="plan.elsewhere" class="child-reason muted">{{ plan.elsewhere.reason }}</p>
</template>

<style scoped>
.child-reason {
  margin: 0;
  font-size: 0.75rem;
}
</style>
