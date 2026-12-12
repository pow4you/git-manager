<script setup lang="ts">
// Element: a star that marks a favourite: filled when on, an outline otherwise. Clicks fall
// through to the caller. The off state is hidden until a parent shows it on hover (class "star").
import { StarIcon } from "lucide-vue-next";
defineProps<{ on: boolean; title: string }>();
</script>

<template>
  <button class="star" :class="{ on }" :title="title" :aria-label="title" :aria-pressed="on">
    <StarIcon :size="12" :fill="on ? 'currentColor' : 'none'" aria-hidden="true" />
  </button>
</template>

<style scoped>
.star {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 1rem;
  height: 1rem;
  padding: 0;
  border-color: transparent;
  background: transparent;
  color: var(--text-muted);
  visibility: hidden;
}

.star.on {
  visibility: visible;
  color: var(--star, #e0a100);
}

.star:hover {
  color: var(--star, #e0a100);
  background: var(--bg-hover);
}
</style>
