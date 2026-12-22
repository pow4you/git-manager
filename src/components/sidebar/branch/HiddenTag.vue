<script setup lang="ts">
// Element: a crossed-out eye on a branch that is hidden from the graph; a click shows it there again.
import { EyeOffIcon } from "@lucide/vue";
import type { Branch } from "@/api";
import { t } from "@/i18n";
import { useHistoryVM } from "@/viewmodels/history";
import IconButton from "@/components/ui/IconButton.vue";

defineProps<{ branch: Branch }>();
const scope = useHistoryVM().scope;
</script>

<template>
  <IconButton
    v-if="scope.isHidden(branch)"
    class="hidden-tag size-pill"
    :title="t('sidebar.hiddenTitle', { branch: branch.name })"
    @click.stop="scope.showBranch(branch)"
    @pointerdown.stop
  >
    <EyeOffIcon :size="12" aria-hidden="true" />
  </IconButton>
</template>
