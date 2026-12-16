<script setup lang="ts">
// Box: one hunk: its head (the box that stages or unstages all of it, not for a commit's file, and
// git's @@ line), then its lines.
import { CheckIcon } from "lucide-vue-next";
import { computed } from "vue";
import { cn } from "@/cn";
import type { SectionName } from "@/composables/useDiff";
import { useDiff } from "@/composables/useDiff";
import { t } from "@/i18n";
import Button from "@/components/ui/Button.vue";
import DiffLine from "../line/DiffLine.vue";

const props = defineProps<{ section: SectionName; index: number }>();
const diff = useDiff();

const hunk = computed(() => diff.section(props.section)?.hunks[props.index]);
const staged = computed(() => props.section === "staged");
const checkClass = computed(() =>
  cn(
    "flex flex-none size-[0.875rem] p-0 border-[0.09375rem] rounded-[0.1875rem] bg-bg border-muted",
    staged.value &&
      "bg-accent border-accent text-accent-contrast hover:enabled:bg-accent hover:enabled:border-accent active:enabled:bg-accent",
  ),
);
</script>

<template>
  <div class="mt-8 mx-13 border border-border rounded-8 overflow-x-auto overflow-y-hidden">
    <div
      class="hunk-head flex items-center gap-8 py-3 px-5 bg-bg-subtle border-b border-border"
      :class="diff.readonly && 'pl-8'"
    >
      <Button
        v-if="!diff.readonly"
        :class="checkClass"
        :disabled="diff.busy || !diff.lineStaging"
        :title="staged ? t('diff.unstageHunk') : t('diff.stageHunk')"
        @click="diff.toggleHunk(props.section, props.index)"
      >
        <CheckIcon v-if="staged" :size="11" :stroke-width="3.5" />
      </Button>
      <span class="min-w-0 truncate font-mono text-12 text-muted">{{ hunk?.header }}</span>
    </div>
    <DiffLine
      v-for="(_, i) in hunk?.lines ?? []"
      :key="i"
      :section="props.section"
      :hunk="props.index"
      :index="i"
    />
  </div>
</template>
