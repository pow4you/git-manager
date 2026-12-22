<script setup lang="ts">
// Element: creates the new branches (under the branch, moving the commits off it, or merging
// them), once the board applies.
import { SplitIcon } from "@lucide/vue";
import { computed } from "vue";
import { t } from "@/i18n";
import Button from "@/components/ui/Button.vue";
import { useResplit } from "./resplit";

const r = useResplit();
const n = computed(() => r.filled.length);
const label = computed(() => {
  if (r.busy) return t("dialogs.resplit.creating");
  if (!n.value) return t("dialogs.resplit.createNone");
  if (r.nesting) return t("dialogs.resplit.createUnder", { n: n.value, branch: r.branch }, n.value);
  if (r.moving) return t("dialogs.resplit.createMoveOff", { n: n.value, branch: r.branch }, n.value);
  if (r.mergeAfter && r.canMerge) return t("dialogs.resplit.createMerge", { n: n.value, target: r.mergeTarget ?? "" }, n.value);
  return t("dialogs.resplit.create", n.value);
});
</script>

<template>
  <Button
    variant="primary"
    :disabled="r.busy || r.loading || r.checking || !r.filled.length || r.problems"
    :title="t('dialogs.resplit.createTitle', { names: r.filled.map((c) => c.name).join(', ') })"
    @click="r.submit"
  >
    <SplitIcon :size="14" aria-hidden="true" />
    {{ label }}
  </Button>
</template>
