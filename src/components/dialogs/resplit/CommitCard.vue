<script setup lang="ts">
// Box: a commit on the board, dragged by the card: its hash and subject, and Move to...; red when
// it does not apply where it is.
import type { PlanCommit } from "@/api";
import { startDrag } from "@/drag";
import MoveSelect from "./MoveSelect.vue";
import { type MoveTarget, useResplit } from "./resplit";

const props = defineProps<{ commit: PlanCommit; from: Exclude<MoveTarget, "new">; conflict?: boolean }>();
const r = useResplit();

function grab(e: PointerEvent) {
  const c = props.commit;
  if (!r.busy) startDrag(e, { tags: ["resplit-card"], id: c.hash, label: `${c.hash.slice(0, 7)} ${c.subject}` });
}
</script>

<template>
  <article class="card" :class="{ conflict }" @pointerdown="grab">
    <div class="card-line">
      <span class="mono muted">{{ commit.hash.slice(0, 7) }}</span>
      <span class="subject" :title="commit.message">{{ commit.subject }}</span>
    </div>
    <MoveSelect :key="r.moveKey" :hash="commit.hash" :from="from" />
  </article>
</template>

<style scoped>
.card {
  display: flex;
  flex-direction: column;
  gap: var(--s5);
  padding: var(--s5) var(--s8);
  background: var(--bg);
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
  cursor: grab;
}

.card.conflict {
  border-color: var(--danger);
  background: var(--diff-del);
}

.card-line {
  display: flex;
  gap: var(--s5);
  min-width: 0;
}

.subject {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
</style>
