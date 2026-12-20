<script setup lang="ts">
// Element: refresh in the Tags header: asks the remotes which tags they have (`git ls-remote
// --tags`). Sync does this too; the answer is kept between runs. A remote that could not be reached
// last time gets a warning badge beside it.
import { RefreshCwIcon } from "@lucide/vue";
import { t } from "@/i18n";
import { useTagsVM } from "@/viewmodels/tags";
import IconButton from "@/components/ui/IconButton.vue";
import RowBadge from "../rows/RowBadge.vue";

const tags = useTagsVM();
</script>

<template>
  <RowBadge v-if="tags.errors.length" tone="warn" :title="tags.checkTitle">{{ t("sidebar.checkTagsUnreachable") }}</RowBadge>
  <IconButton :title="tags.checkTitle" :disabled="tags.checking" @click="tags.check()">
    <RefreshCwIcon :class="{ 'animate-spin': tags.checking }" :size="12" aria-hidden="true" />
  </IconButton>
</template>
