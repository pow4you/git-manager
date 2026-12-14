<script setup lang="ts">
// Box: one search result: its icon, the label with the matched letters bold (a folder muted), and
// a muted detail on the right. Clicks and mouse moves fall through to the palette.
import type { Result } from "@/stores/search";
import MatchText from "@/components/ui/MatchText.vue";
import ResultIcon from "./ResultIcon.vue";

defineProps<{ result: Result; positions: readonly number[]; active: boolean }>();
</script>

<template>
  <div
    class="result"
    :class="{ active, disabled: !!result.disabled }"
    role="option"
    :aria-selected="active"
    :title="typeof result.disabled === 'string' ? result.disabled : undefined"
  >
    <ResultIcon :result="result" />
    <MatchText class="label" :text="result.label" :positions="positions" :dim="result.dim" />
    <span v-if="result.detail" class="detail">{{ result.detail }}</span>
  </div>
</template>

<style scoped>
.result {
  display: flex;
  align-items: center;
  gap: var(--s8);
  min-height: 1.75rem;
  padding: var(--s2) var(--s8);
  border-radius: 0.25rem;
  cursor: default;
}

.result.active {
  background: var(--bg-hover);
}

.result.disabled {
  color: var(--text-muted);
}

.detail {
  flex: 0 1 auto;
  margin-left: auto;
  padding-left: var(--s13);
  max-width: 50%;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: var(--fs-xs);
  color: var(--text-muted);
}
</style>
