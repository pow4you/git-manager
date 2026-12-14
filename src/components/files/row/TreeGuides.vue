<script setup lang="ts">
// Element: one column per enclosing folder, with a line under that folder's chevron; darker for a
// folder that holds the selected file.
import { useTree } from "../treeContext";

defineProps<{ parents: string[] }>();
const tree = useTree();
</script>

<template>
  <span class="guides" aria-hidden="true"
    ><span v-for="g in parents" :key="g" class="guide" :class="{ lit: !!tree.selected?.startsWith(`${g}/`) }"
  /></span>
</template>

<style scoped>
.guides {
  flex: none;
  display: flex;
  align-self: stretch;
  margin-right: calc(var(--s5) * -1);
}

.guide {
  position: relative;
  width: 1.25rem;
}

.guide::before {
  content: "";
  position: absolute;
  top: 0;
  bottom: 0;
  left: 0.40625rem;
  width: 0.0625rem;
  background: var(--border);
}

.guide.lit::before {
  background: var(--text-muted);
}
</style>
