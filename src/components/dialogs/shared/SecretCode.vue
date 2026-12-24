<script setup lang="ts">
// Box: the lines around something that looks like a credential, as the commit has them, with the
// part that was matched marked. Read when it opens: until then the value stays masked.
import { nextTick, onMounted, ref } from "vue";
import type { Finding, SecretLines } from "@/gateway/forge";
import { errorText } from "@/format";
import { useForgeVM } from "@/viewmodels/forge";

const props = defineProps<{ finding: Finding }>();
const found = ref<SecretLines | null>(null);
const error = ref("");
const match = ref<HTMLElement>();

onMounted(async () => {
  try {
    found.value = await useForgeVM().secretLines(props.finding);
    await nextTick();
    // It may be far to the right in a long line, or below the end of the list.
    match.value?.scrollIntoView({ block: "center", inline: "nearest" });
  } catch (e) {
    error.value = errorText(e);
  }
});

const LINE = "grid grid-cols-[3rem_auto] pr-8";
/** Stays in sight when a long line is scrolled. */
const NUMBER = "sticky -left-2 pr-8 bg-bg text-right text-muted select-none";
</script>

<template>
  <p v-if="error" class="[overflow-wrap:anywhere]">{{ error }}</p>
  <div v-else-if="found" class="mt-5 mb-8 py-5 border border-border rounded-8 bg-bg overflow-x-auto font-mono text-12">
    <div class="w-max min-w-full whitespace-pre select-text">
      <div v-for="(l, i) in found.above" :key="`a${i}`" :class="LINE">
        <span :class="NUMBER">{{ finding.line - found.above.length + i }}</span><span>{{ l }}</span>
      </div>
      <div :class="LINE" class="bg-diff-del">
        <span :class="NUMBER">{{ finding.line }}</span>
        <span>{{ found.before }}<mark ref="match" class="rounded-[0.125rem] bg-(--diff-del-word) text-fg font-semibold">{{ found.value }}</mark>{{ found.after }}</span>
      </div>
      <div v-for="(l, i) in found.below" :key="`b${i}`" :class="LINE">
        <span :class="NUMBER">{{ finding.line + 1 + i }}</span><span>{{ l }}</span>
      </div>
    </div>
  </div>
</template>
