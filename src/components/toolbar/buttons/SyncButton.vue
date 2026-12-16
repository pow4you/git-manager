<script setup lang="ts">
// Element: fetches every remote, reloads the repository, and updates pull requests and checks.
// The app also syncs on its own (useAutoSync); this is for "now, please".
import { RefreshCwIcon } from "lucide-vue-next";
import ToolbarButton from "../ToolbarButton.vue";
import { t } from "@/i18n";
import { useOperationsStore } from "@/stores/operations";
import { useRepoStore } from "@/stores/repo";

const operations = useOperationsStore();
const repo = useRepoStore();
</script>

<template>
  <ToolbarButton
    :label="repo.fetching ? t('toolbar.syncing') : t('toolbar.sync')"
    collapse="late"
    :disabled="repo.fetching"
    :title="t('toolbar.syncTitle')"
    @click="operations.syncNow"
  >
    <template #lead>
      <RefreshCwIcon class="ico" :class="{ spin: repo.fetching }" :size="15" :stroke-width="1.75" aria-hidden="true" />
    </template>
  </ToolbarButton>
</template>

<style scoped>
.ico {
  flex: none;
}

.spin {
  animation: spin var(--dur-loop) linear infinite;
}

@keyframes spin {
  to {
    transform: rotate(360deg);
  }
}

@media (prefers-reduced-motion: reduce) {
  .spin {
    animation: none;
  }
}
</style>
