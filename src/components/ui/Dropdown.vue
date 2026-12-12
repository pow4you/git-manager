<script setup lang="ts">
// Box: a button (slot "button") and, while open, a panel below it (default slot). A click outside
// or Escape closes it. Whatever is inside reaches toggle and close through useDropdown().
import { onBeforeUnmount, onMounted, provide, ref } from "vue";
import { useEscapeLayer } from "@/layers";
import { DROPDOWN } from "./dropdown";

const open = ref(false);
const root = ref<HTMLElement | null>(null);

const close = () => (open.value = false);
provide(DROPDOWN, { open, toggle: () => (open.value = !open.value), close });
useEscapeLayer(close, () => open.value);

function onDocClick(e: MouseEvent) {
  if (root.value && !root.value.contains(e.target as Node)) close();
}
onMounted(() => document.addEventListener("mousedown", onDocClick));
onBeforeUnmount(() => document.removeEventListener("mousedown", onDocClick));
</script>

<template>
  <div ref="root" class="dropdown">
    <slot name="button" />
    <slot v-if="open" />
  </div>
</template>

<style scoped>
.dropdown {
  position: relative;
}
</style>
