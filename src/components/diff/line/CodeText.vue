<script setup lang="ts">
// Element: the text of a line of code: in its colours once there are some, plain until then, with
// the words that changed marked a shade stronger than the line (which sets --word-bg).
import { computed } from "vue";
import type { Token } from "@/highlight";
import type { Ranges } from "@/inlineDiff";
import { markRanges } from "@/inlineDiff";

const props = defineProps<{ text: string; tokens?: Token[]; words?: Ranges }>();
const pieces = computed(() => markRanges(props.tokens ?? [{ content: props.text.replace(/\r$/, ""), style: "" }], props.words ?? []));
</script>

<template>
  <span
    v-for="(p, n) in pieces"
    :key="n"
    :class="[p.style && 'text-(--light) [:root[data-theme=dark]_&]:text-(--dark)', p.changed && 'rounded-[0.125rem] bg-(--word-bg)']"
    :style="p.style || undefined"
    :data-changed="p.changed || undefined"
    >{{ p.content }}</span
  >
</template>
