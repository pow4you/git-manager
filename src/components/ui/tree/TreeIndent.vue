<script setup lang="ts">
// Element: a tree row's indent: one column per level, with a guide line under the chevron of the
// folder above. `lit` darkens the lines of the levels that lead to the selected item.
defineProps<{ depth: number; lit?: readonly boolean[] }>();
</script>

<template>
  <span v-if="depth > 0" class="guides" aria-hidden="true"
    ><span v-for="i in depth" :key="i" class="guide" :class="{ lit: !!lit?.[i - 1] }"
  /></span>
</template>

<style scoped>
/* A level is a chevron plus the row's gap, so a child's chevron sits under its parent's icon. The
   negative margin takes back the gap the row puts after the indent. */
.guides {
  flex: none;
  display: flex;
  align-self: stretch;
  margin-right: calc(var(--s5) * -1);
}

.guide {
  position: relative;
  width: calc(var(--fold) + var(--s5));
}

.guide::before {
  content: "";
  position: absolute;
  top: 0;
  bottom: 0;
  left: calc(var(--fold) / 2);
  width: 0.0625rem;
  background: var(--border);
}

.guide.lit::before {
  background: var(--text-muted);
}
</style>
