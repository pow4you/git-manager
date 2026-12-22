<script setup lang="ts">
// Element: under a long diff's first part: shows the next lines, and says how many are left.
import { ChevronDownIcon } from "@lucide/vue";
import { t } from "@/i18n";
import Button from "@/components/ui/Button.vue";
import { MORE_LINES, useDiff } from "@/composables/useDiff";

defineProps<{ left: number }>();
const diff = useDiff();
</script>

<template>
  <div class="flex items-center gap-8 mt-8 mx-13 text-12 text-muted">
    <Button :disabled="diff.loading" @click="diff.showMore()">
      <ChevronDownIcon :size="14" aria-hidden="true" />
      {{ t("diff.more", { n: Math.min(left, MORE_LINES).toLocaleString() }, Math.min(left, MORE_LINES)) }}
    </Button>
    <span v-if="left > MORE_LINES">{{ t("diff.left", { n: left.toLocaleString() }) }}</span>
  </div>
</template>
