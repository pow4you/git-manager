<script setup lang="ts">
// Box: the lines around something that looks like a credential, as the commit has them, with the
// part that was matched marked. Read when it opens: until then the value stays masked.
import { computed, nextTick, onMounted, ref } from "vue";
import type { Finding, SecretLines } from "@/gateway/forge";
import type { CodeLine } from "@/codeLines";
import { errorText } from "@/format";
import type { Ranges } from "@/inlineDiff";
import { useForgeVM } from "@/viewmodels/forge";
import CodeLines from "@/components/diff/CodeLines.vue";

const props = defineProps<{ finding: Finding }>();
const found = ref<SecretLines | null>(null);
const error = ref("");
const box = ref<HTMLElement>();

onMounted(async () => {
  try {
    found.value = await useForgeVM().secretLines(props.finding);
    await nextTick();
    // It may be far to the right in a long line, or below the end of the list.
    box.value?.querySelector("[data-changed]")?.scrollIntoView({ block: "center", inline: "nearest" });
  } catch (e) {
    error.value = errorText(e);
  }
});

const lines = computed(() => {
  const [f, no, path] = [found.value, props.finding.line, props.finding.path];
  if (!f) return [];
  const plain = (text: string, newNo: number): CodeLine => ({ kind: " ", text, newNo, path });
  return [
    ...f.above.map((l, i) => plain(l, no - f.above.length + i)),
    { ...plain(f.before + f.value + f.after, no), kind: "!", sign: " " } satisfies CodeLine,
    ...f.below.map((l, i) => plain(l, no + 1 + i)),
  ];
});
const marks = computed(() => {
  const f = found.value;
  return new Map<number, Ranges>(f ? [[f.above.length, [[f.before.length, f.before.length + f.value.length]]]] : []);
});
</script>

<template>
  <p v-if="error" class="[overflow-wrap:anywhere]">{{ error }}</p>
  <div v-else-if="found" ref="box" class="mt-5 mb-8 py-5 border border-border rounded-8 bg-bg text-12 select-text overflow-x-auto"><CodeLines :lines="lines" :marks="marks" /></div>
</template>
