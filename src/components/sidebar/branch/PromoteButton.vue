<script setup lang="ts">
// Element: on integration and testing: merges into the next branch of the chain.
import { computed } from "vue";
import type { Branch } from "@/api";
import { t } from "@/i18n";
import Button from "@/components/ui/Button.vue";
import { useBranchesVM } from "@/viewmodels/branches";

const props = defineProps<{ branch: Branch }>();
const branches = useBranchesVM();

/** Integration goes to testing, testing to production. */
const target = computed(() => {
  const r = branches.roles;
  const name = props.branch.branch;
  if (!r) return null;
  if (name === r.integration && r.testing) return r.testing;
  if (name === r.testing && r.production) return r.production;
  return null;
});
</script>

<template>
  <Button
    v-if="target"
    class="shrink-0 py-0 px-5 text-10 leading-pill"
    :title="t('sidebar.promoteTitle', { branch: branch.branch, target })"
    @click.stop="branches.promote(branch.branch, target)"
  >
    {{ t("sidebar.promote") }}
  </Button>
</template>
