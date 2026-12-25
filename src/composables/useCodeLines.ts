import { computed, shallowRef, watch } from "vue";
import type { CodeLine } from "@/codeLines";
import { colourLines } from "@/codeLines";
import type { Token } from "@/highlight";
import { changedWords } from "@/inlineDiff";

/** The colours and the changed words of lines, by index. The colours come when the grammar has run. */
export function useCodeLines(lines: () => CodeLine[]) {
  const tokens = shallowRef(new Map<number, Token[]>());
  watch(
    lines,
    async (all, _, onCleanup) => {
      let mine = true;
      onCleanup(() => (mine = false));
      tokens.value = new Map();
      // Colours are only for looks: without them the text stays plain.
      const found = await colourLines(all).catch(() => null);
      if (mine && found) tokens.value = found;
    },
    { immediate: true },
  );
  const words = computed(() => changedWords(lines().map((l) => ({ kind: l.kind ?? "", text: l.text }))));
  return { tokens, words };
}
