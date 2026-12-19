<script setup lang="ts">
// Box: graph search, above the graph: the field, "3 of 12", previous and next, "In changes",
// older matches, and close. Enter goes to the next match, Shift+Enter to the previous, Escape
// closes.
import { ChevronDownIcon, ChevronUpIcon, XIcon } from "@lucide/vue";
import { nextTick, ref, watch } from "vue";
import { t } from "@/i18n";
import { useEscapeLayer } from "@/layers";
import { useGraphSearchStore } from "@/stores/graphSearch";
import FilterInput from "@/components/ui/FilterInput.vue";
import Button from "@/components/ui/Button.vue";
import IconButton from "@/components/ui/IconButton.vue";
import MatchCount from "./MatchCount.vue";

const search = useGraphSearchStore();
const root = ref<HTMLElement | null>(null);

useEscapeLayer(() => search.close());

// Ctrl+F while open puts the cursor back in the field.
watch(
  () => search.focus,
  () => void nextTick(() => root.value?.querySelector("input")?.select()),
);

function onKey(e: KeyboardEvent) {
  if (e.key !== "Enter") return;
  e.preventDefault();
  search.step(e.shiftKey ? -1 : 1);
}
</script>

<template>
  <div ref="root" class="bar flex items-center gap-5 py-5 px-8 border-b border-border bg-bg" role="search">
    <FilterInput
      autofocus
      :model-value="search.query"
      class="flex-[1_1_14rem] min-w-[8rem]"
      :placeholder="t('history.search.placeholder')"
      @update:model-value="search.setQuery"
      @keydown="onKey"
    />
    <MatchCount />
    <IconButton :title="t('history.search.prev')" :disabled="!search.matches.length" @click="search.step(-1)">
      <ChevronUpIcon :size="14" aria-hidden="true" />
    </IconButton>
    <IconButton :title="t('history.search.next')" :disabled="!search.matches.length" @click="search.step(1)">
      <ChevronDownIcon :size="14" aria-hidden="true" />
    </IconButton>
    <label class="diffs inline-flex items-center gap-5 text-12 text-muted whitespace-nowrap" :title="t('history.search.inDiffsTitle')">
      <input v-model="search.diffs" type="checkbox" />
      {{ t("history.search.inDiffs") }}
    </label>
    <Button v-if="search.older" variant="link" class="text-12" :title="t('history.search.olderTitle')" @click="search.loadOlder">
      {{ t("history.search.older", search.older) }}
    </Button>
    <IconButton :title="t('history.search.close')" @click="search.close">
      <XIcon :size="14" aria-hidden="true" />
    </IconButton>
  </div>
</template>
