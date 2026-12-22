<script setup lang="ts">
// Box: one commit before and after: both hashes, the subject, its new branch and how it changed.
// A changed one unfolds to the difference between its two patches.
import { computed, ref } from "vue";
import { ArrowRightIcon } from "@lucide/vue";
import type { PatchPair } from "@/api";
import { shortSha } from "@/format";
import { t } from "@/i18n";
import Button from "@/components/ui/Button.vue";
import FoldChevron from "@/components/ui/tree/FoldChevron.vue";

const props = defineProps<{ pair: PatchPair }>();
const open = ref(false);
const lines = computed(() => props.pair.diff.replace(/\n$/, "").split("\n"));

const COLORS = { same: "text-muted", changed: "text-warn", gone: "text-danger", new: "text-ok" };
const lineColor = (line: string) => (line.startsWith("+") ? "bg-diff-add" : line.startsWith("-") ? "bg-diff-del" : "text-muted");
</script>

<template>
  <li class="[&+&]:border-t border-border">
    <component
      :is="pair.diff ? Button : 'div'"
      v-bind="pair.diff ? { variant: 'quiet', type: 'button', 'aria-expanded': open } : {}"
      class="flex w-full items-center justify-start gap-8 min-w-0 h-auto py-5 px-8 text-left font-normal rounded-none"
      @click="open = !open"
    >
      <FoldChevron :open="open" :class="{ invisible: !pair.diff }" />
      <span class="font-mono text-12 text-muted w-[3.75rem]">{{ pair.old ? shortSha(pair.old) : "" }}</span>
      <ArrowRightIcon class="shrink-0 text-muted" :size="14" aria-hidden="true" />
      <span class="font-mono text-12 text-muted w-[3.75rem]">{{ pair.new ? shortSha(pair.new) : "" }}</span>
      <span class="flex-1 min-w-0 truncate" :title="pair.subject">{{ pair.subject }}</span>
      <span v-if="pair.branch" class="max-w-[10rem] truncate text-12 text-muted" :title="pair.branch">{{ pair.branch }}</span>
      <span class="text-12" :class="COLORS[pair.change]" :title="t(`dialogs.patches.changeTitle.${pair.change}`)">{{ t(`dialogs.patches.change.${pair.change}`) }}</span>
    </component>
    <div v-if="open && pair.diff" class="border-t border-border">
      <p class="my-5 mx-8 text-12 text-muted">{{ t("dialogs.patches.legend") }}</p>
      <div class="max-h-[21rem] overflow-auto pb-5 font-mono text-12 select-text">
        <div class="w-max min-w-full">
          <div v-for="(line, i) in lines" :key="i" class="px-8 whitespace-pre" :class="lineColor(line)">{{ line || " " }}</div>
        </div>
      </div>
    </div>
  </li>
</template>
