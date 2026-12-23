<script setup lang="ts">
// Element: a branch that is different now, how, and the button that brings only it back.
import { ArchiveRestoreIcon } from "@lucide/vue";
import { shortSha } from "@/format";
import type { BranchThen } from "@/gateway/undo";
import { t } from "@/i18n";
import { branchChange } from "@/timeline";
import Button from "@/components/ui/Button.vue";
import { useTimeline } from "./timeline";

defineProps<{ branch: BranchThen }>();
const d = useTimeline();
</script>

<template>
  <li class="flex items-center gap-8 min-h-row px-8 [&+&]:border-t border-border">
    <span class="flex-1 min-w-0 truncate font-semibold" :title="branch.name">{{ branch.name }}</span>
    <span class="text-12 text-muted whitespace-nowrap">
      {{ t(`dialogs.timeline.now.${branchChange(branch)}`, { then: shortSha(branch.then ?? ""), now: shortSha(branch.now ?? "") }) }}
    </span>
    <Button
      v-if="branch.then"
      variant="quiet"
      type="button"
      class="py-2 px-5 text-12"
      :disabled="!!d.blocked || !!branch.elsewhere"
      :title="d.blocked ?? (branch.elsewhere ? t('dialogs.timeline.elsewhere', { path: branch.elsewhere }) : t('dialogs.timeline.branchTitle', { name: branch.name }))"
      @click="d.restoreBranch(branch.name)"
    >
      <ArchiveRestoreIcon :size="12" aria-hidden="true" />{{ t("dialogs.timeline.restore") }}
    </Button>
  </li>
</template>
