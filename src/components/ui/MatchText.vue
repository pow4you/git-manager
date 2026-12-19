<script setup lang="ts">
// Element: a text with the letters a search matched in bold, and its first `dim` letters muted
// (the folder of `feat/search` while searching). `hit` stays as a name for the doc screenshots.
import { computed } from "vue";
import { parts } from "@/fuzzy";

const props = defineProps<{ text: string; positions?: readonly number[]; dim?: number }>();

const runs = computed(() => {
  const dim = props.dim ?? 0;
  const pos = props.positions ?? [];
  const head = parts(props.text.slice(0, dim), pos.filter((p) => p < dim));
  const tail = parts(
    props.text.slice(dim),
    pos.filter((p) => p >= dim).map((p) => p - dim),
  );
  return [...head.map((p) => ({ ...p, dim: true })), ...tail.map((p) => ({ ...p, dim: false }))];
});
</script>

<template>
  <span class="min-w-0 truncate"
    ><span v-for="(r, i) in runs" :key="i" :class="[r.hit && 'hit font-bold text-accent', r.dim && 'text-muted']">{{ r.text }}</span></span
  >
</template>

