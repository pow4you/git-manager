<script setup lang="ts">
// Box: an action at the top of the branch picker (Fetch, Pull, Push, Commit, New branch): its
// name and shortcut; the git command, or why it is unavailable, as the tooltip.
import type { AppAction } from "@/menus/app";
import MatchText from "@/components/ui/MatchText.vue";
import PickerRow from "./PickerRow.vue";

defineProps<{ action: AppAction; positions: readonly number[]; active: boolean }>();
</script>

<template>
  <PickerRow
    :active="active"
    :class="{ disabled: !!action.disabled }"
    :title="typeof action.disabled === 'string' ? action.disabled : action.command"
  >
    <span class="lead" />
    <MatchText :text="action.label" :positions="positions" />
    <kbd v-if="action.shortcut" class="shortcut">{{ action.shortcut }}</kbd>
  </PickerRow>
</template>

<style scoped>
.lead {
  flex: none;
  width: var(--fold);
}

.disabled {
  color: var(--text-muted);
}

.shortcut {
  margin-left: auto;
  font: inherit;
  font-size: var(--fs-xs);
  color: var(--text-muted);
}
</style>
