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
  gap: 0.5rem;
  min-height: 1.75rem;
  padding: 0.125rem 0.5rem;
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
  padding-left: 0.75rem;
  max-width: 50%;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 0.6875rem;
  color: var(--text-muted);
}
</style>
