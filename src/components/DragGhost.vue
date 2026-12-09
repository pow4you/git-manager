<script setup lang="ts">
// The label that follows the pointer during a drag, with what dropping here would do.
import { drag } from "../drag";
</script>

<template>
  <div v-if="drag.payload" class="ghost" :style="{ transform: `translate(${drag.x + 14}px, ${drag.y + 10}px)` }">
    <span class="what">{{ drag.payload.label }}</span>
    <span v-if="drag.hint" class="hint">{{ drag.hint }}</span>
  </div>
</template>

<style scoped>
.ghost {
  position: fixed;
  left: 0;
  top: 0;
  z-index: 100;
  display: flex;
  flex-direction: column;
  gap: 1px;
  max-width: 320px;
  padding: 4px 8px;
  border: 1px solid var(--border);
  border-radius: var(--radius);
  background: var(--bg);
  box-shadow: 0 4px 14px rgb(0 0 0 / 18%);
  pointer-events: none;
  font-size: 12px;
}

.what {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-weight: 600;
}

.hint {
  color: var(--accent);
}
</style>
