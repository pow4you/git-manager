<script setup lang="ts">
// Element: a tree row's indent: one column per level, with a guide line under the chevron of the
// folder above. `lit` darkens the lines of the levels that lead to the selected item.
defineProps<{ depth: number; lit?: readonly boolean[] }>();
</script>

<template>
  <!-- A level is a chevron plus the row's gap, so a child's chevron sits under its parent's icon.
       The negative margin takes back the gap the row puts after the indent. -->
  <span v-if="depth > 0" class="flex shrink-0 self-stretch -mr-5" aria-hidden="true"
    ><span
      v-for="i in depth"
      :key="i"
      class="relative w-[calc(var(--fold)+var(--s5))] before:absolute before:inset-y-0 before:left-[calc(var(--fold)/2)] before:w-px"
      :class="lit?.[i - 1] ? 'before:bg-muted' : 'before:bg-border'"
  /></span>
</template>
