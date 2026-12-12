<script setup lang="ts">
// Element: a small staging box, ticked when on.
defineProps<{ on: boolean }>();
</script>

<template>
  <span class="check" :class="{ on }" />
</template>

<style scoped>
.check {
  width: 0.75rem;
  height: 0.75rem;
  border: 0.09375rem solid var(--text-muted);
  border-radius: 0.1875rem;
  background: var(--bg);
  flex: none;
}

.check.on {
  background: var(--accent);
  border-color: var(--accent);
  position: relative;
}

.check.on::after {
  content: "";
  position: absolute;
  left: 50%;
  top: 45%;
  width: 0.1875rem;
  height: 0.375rem;
  border: solid var(--accent-contrast);
  border-width: 0 0.09375rem 0.09375rem 0;
  transform: translate(-50%, -50%) rotate(45deg);
}
</style>
