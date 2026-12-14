<script setup lang="ts">
// Element: refresh in the Tags header: asks the remotes which tags they have (`git ls-remote
// --tags`). Sync does this too; the answer is kept between runs.
import { computed } from "vue";
import { RefreshCwIcon } from "lucide-vue-next";
import { relativeTime } from "@/api";
import { t } from "@/i18n";
import { useTagsStore } from "@/stores/tags";
import IconButton from "@/components/ui/IconButton.vue";

const tags = useTagsStore();
const title = computed(() => {
  const when = tags.remote?.checked;
  const base = when ? t("sidebar.checkTagsWhen", { when: relativeTime(when) }) : t("sidebar.checkTags");
  const failed = tags.errors.map(([remote, e]) => `${remote}: ${e}`);
  return failed.length ? [base, t("sidebar.checkTagsFailed"), ...failed].join("\n") : base;
});
</script>

<template>
  <IconButton class="check" :class="{ spinning: tags.checking, failed: tags.errors.length > 0 }" :title="title" :disabled="tags.checking" @click="tags.check()">
    <RefreshCwIcon :size="12" aria-hidden="true" />
  </IconButton>
</template>

<style scoped>
.check {
  width: 1.25rem;
  height: 1.25rem;
}

/* The last check could not reach a remote: the marks may be out of date. */
.failed {
  color: var(--danger, #c62828);
}

.spinning svg {
  animation: spin 1s linear infinite;
}

@keyframes spin {
  to {
    transform: rotate(360deg);
  }
}
</style>
