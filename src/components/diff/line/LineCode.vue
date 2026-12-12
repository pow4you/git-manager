<script setup lang="ts">
// Element: a line's code, highlighted once the grammar has run, plain until then.
import { computed } from "vue";
import type { SectionName } from "@/composables/useDiff";
import { useDiff } from "@/composables/useDiff";
import NoNewlineMark from "./NoNewlineMark.vue";

const props = defineProps<{ section: SectionName; hunk: number; index: number }>();
const diff = useDiff();

const line = computed(() => diff.section(props.section)?.hunks[props.hunk]?.lines[props.index]);
const tokens = computed(() => diff.tokens.get(`${props.section}:${props.hunk}:${props.index}`));
</script>

<template>
  <code class="code"
    ><template v-if="tokens"
      ><span v-for="(tok, n) in tokens" :key="n" class="tok" :style="tok.style">{{ tok.content }}</span></template
    ><template v-else>{{ line?.text.replace(/\r$/, "") }}</template
    ><NoNewlineMark v-if="line?.noNewline"
  /></code>
</template>

<style scoped>
.code {
  white-space: pre;
  padding-right: 0.75rem;
  font-family: inherit;
  user-select: text;
}

.tok {
  color: var(--light);
}

:root[data-theme="dark"] .tok {
  color: var(--dark);
}
</style>
