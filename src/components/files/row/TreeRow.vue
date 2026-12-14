<script setup lang="ts">
// Box: a row of a file tree; what it holds comes in the slot.
</script>

<template>
  <li class="row" role="treeitem"><slot /></li>
</template>

<style scoped>
.row {
  display: flex;
  align-items: center;
  gap: var(--s5);
  padding: 0 var(--s8) 0 var(--s5);
  min-height: var(--row-height);
  cursor: default;
}

.row:hover {
  background: var(--bg-hover);
}

.row.active {
  background: var(--bg-selected);
  box-shadow: var(--selected-mark);
}

.tree:focus-visible .row.active {
  outline: 0.0625rem solid var(--accent);
  outline-offset: -0.0625rem;
}
</style>
