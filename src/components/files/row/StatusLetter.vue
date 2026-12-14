<script setup lang="ts">
// Element: the file's status letter (A, M, D, R, C, T, U, ?), coloured by what happened to it.
defineProps<{ status: string; title?: string }>();
</script>

<template>
  <span class="status" :class="'s-' + status" :title="title ?? status">{{ status }}</span>
</template>

<style scoped>
.status {
  flex: none;
  width: 0.875rem;
  font-family: var(--mono);
  font-size: var(--fs-xs);
  font-weight: 600;
  text-align: center;
}

.s-A,
.s-\? {
  color: var(--ok);
}

.s-D,
.s-U {
  color: var(--danger);
}

.s-M,
.s-T {
  color: var(--status-modified);
}

.s-R,
.s-C {
  color: var(--status-renamed);
}
</style>
