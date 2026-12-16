<script setup lang="ts">
// Element: refresh in the Tags header: asks the remotes which tags they have (`git ls-remote
// --tags`). Sync does this too; the answer is kept between runs. A remote that could not be reached
// last time gets a warning badge beside it.
import { computed } from "vue";
import { RefreshCwIcon } from "lucide-vue-next";
import { relativeTime } from "@/api";
import { t } from "@/i18n";
import { useTagsStore } from "@/stores/tags";
import IconButton from "@/components/ui/IconButton.vue";
import RowBadge from "../rows/RowBadge.vue";

const tags = useTagsStore();
const title = computed(() => {
  const when = tags.remote?.checked;
  const base = when ? t("sidebar.checkTagsWhen", { when: relativeTime(when) }) : t("sidebar.checkTags");
  const failed = tags.errors.map(([remote, e]) => `${remote}: ${e}`);
  return failed.length ? [base, t("sidebar.checkTagsFailed"), ...failed].join("\n") : base;
});
</script>

<template>
  <RowBadge v-if="tags.errors.length" tone="warn" :title="title">{{ t("sidebar.checkTagsUnreachable") }}</RowBadge>
  <IconButton :title="title" :disabled="tags.checking" @click="tags.check()">
    <RefreshCwIcon :class="{ 'animate-spin': tags.checking }" :size="12" aria-hidden="true" />
  </IconButton>
</template>
