<script setup lang="ts">
// Element: the staging box of a changed line. Press to pick it, drag to pick several; letting go
// stages them (or unstages them in the staged section). Empty for a commit's file.
import { computed } from "vue";
import type { SectionName } from "@/composables/useDiff";
import { useDiff } from "@/composables/useDiff";
import StageMark from "./StageMark.vue";

const props = defineProps<{ section: SectionName; hunk: number; index: number }>();
const diff = useDiff();

const change = computed(() => diff.section(props.section)?.hunks[props.hunk]?.lines[props.index]?.kind !== " ");
</script>

<template>
  <span
    v-if="!diff.readonly"
    class="gutter"
    :class="{ change }"
    @mousedown="change && diff.gutterDown($event, props.section, props.hunk, props.index)"
    @mouseenter="diff.gutterEnter(props.section, props.hunk, props.index)"
  >
    <StageMark v-if="change" :on="props.section === 'staged'" />
  </span>
</template>

<style scoped>
.gutter {
  display: flex;
  align-items: center;
  justify-content: center;
}

.gutter.change {
  cursor: pointer;
}

.gutter.change:hover .check {
  border-color: var(--accent);
}
</style>
