<script setup lang="ts">
// Box: search everything (Ctrl+P), floating over the window: one field, then the search store's
// groups. Up and Down move, Enter picks, Escape or a click outside closes.
import { nextTick, ref, watch } from "vue";
import { t } from "@/i18n";
import { useEscapeLayer } from "@/layers";
import type { Result } from "@/stores/search";
import { useSearchStore } from "@/stores/search";
import FilterInput from "@/components/ui/FilterInput.vue";
import ResultGroup from "./ResultGroup.vue";

const search = useSearchStore();
const list = ref<HTMLElement | null>(null);
const hovered = ref<string | null>(null);

useEscapeLayer(() => search.close());

// Keep the highlighted result in view.
watch(
  () => search.active,
  () => void nextTick(() => list.value?.querySelector("[aria-selected=true]")?.scrollIntoView({ block: "nearest" })),
);

function pick(r: Result, el: Element | null | undefined) {
  const box = el?.getBoundingClientRect();
  search.pick(r, { x: box ? box.left + 32 : window.innerWidth / 2, y: box ? box.bottom : window.innerHeight / 3 });
}

function onKey(e: KeyboardEvent) {
  if (e.key === "ArrowDown") search.move(1);
  else if (e.key === "ArrowUp") search.move(-1);
  else if (e.key === "Enter") {
    const r = search.active && search.resultOf(search.active);
    if (r) pick(r, list.value?.querySelector("[aria-selected=true]"));
  } else return;
  e.preventDefault();
}

function hover(key: string) {
  // Only a real mouse move highlights, not a row scrolling under a still pointer.
  if (hovered.value === key) return;
  hovered.value = key;
  search.setActive(key);
}
</script>

<template>
  <div
    class="fixed inset-0 z-30 flex justify-center items-start pt-[12vh] bg-[rgb(0_0_0/0.12)]"
    @mousedown.self="search.close()"
  >
    <div
      class="palette flex flex-col w-[min(40rem,94vw)] max-h-[70vh] p-5 bg-bg border border-border rounded-13 shadow-pop"
      role="dialog"
      :aria-label="t('search.title')">
      <FilterInput
        :model-value="search.query"
        class="mb-5 p-8 text-16"
        :placeholder="t('search.placeholder')"
        @update:model-value="search.setQuery"
        @keydown="onKey"
      />
      <div ref="list" class="min-h-0 overflow-auto" role="listbox">
        <ResultGroup
          v-for="g in search.groups"
          :key="g.kind"
          :group="g"
          :active="search.active"
          @pick="pick"
          @hover="hover"
          @more="search.expand(g.kind)"
        />
        <div v-if="search.commitsLoading && search.query.trim()" class="py-5 px-8 text-muted">{{ t("search.searchingCommits") }}</div>
        <div v-else-if="!search.groups.length" class="py-5 px-8 text-muted">{{ t("search.nothing") }}</div>
      </div>
    </div>
  </div>
</template>

