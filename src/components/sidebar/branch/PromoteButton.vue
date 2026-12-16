<script setup lang="ts">
// Element: on integration and testing: merges into the next branch of the chain.
import { computed } from "vue";
import type { Branch } from "@/api";
import { t } from "@/i18n";
import { useOperationsStore } from "@/stores/operations";
import { useRepoStore } from "@/stores/repo";

const props = defineProps<{ branch: Branch }>();
const repo = useRepoStore();
const operations = useOperationsStore();

/** Integration goes to testing, testing to production. */
const target = computed(() => {
  const r = repo.roles;
  const name = props.branch.branch;
  if (!r) return null;
  if (name === r.integration && r.testing) return r.testing;
  if (name === r.testing && r.production) return r.production;
  return null;
});
</script>

<template>
  <button
    v-if="target"
    class="mini row-action"
    :title="t('sidebar.promoteTitle', { branch: branch.branch, target })"
    @click.stop="operations.promote(branch.branch, target)"
  >
    {{ t("sidebar.promote") }}
  </button>
</template>

<style scoped>
.row-action {
  flex: none;
  padding: 0 var(--s5);
  font-size: var(--fs-xs);
  line-height: 1rem;
  font-weight: 500;
}
</style>
