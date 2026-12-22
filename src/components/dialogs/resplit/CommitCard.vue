<script setup lang="ts">
// Box: a commit on the board, dragged by the card: its hash and subject, and Move to...; red when
// it does not apply where it is.
import type { PlanCommit } from "@/api";
import { startDrag } from "@/drag";
import MoveSelect from "./MoveSelect.vue";
import { shortSha } from "@/format";
import { type MoveTarget, useResplit } from "./resplit";

const props = defineProps<{ commit: PlanCommit; from: Exclude<MoveTarget, "new">; conflict?: boolean }>();
const r = useResplit();

function grab(e: PointerEvent) {
  const c = props.commit;
  if (!r.busy) startDrag(e, { tags: ["resplit-card"], id: c.hash, label: `${shortSha(c.hash)} ${c.subject}` });
}
</script>

<template>
  <article
    class="card flex flex-col gap-5 py-5 px-8 border rounded-8 cursor-grab"
    :class="conflict ? 'border-danger bg-diff-del' : 'border-border bg-bg'"
    @pointerdown="grab"
  >
    <div class="flex gap-5 min-w-0">
      <span class="font-mono text-12 text-muted">{{ shortSha(commit.hash) }}</span>
      <span class="flex-1 min-w-0 truncate" :title="commit.message">{{ commit.subject }}</span>
    </div>
    <MoveSelect :key="r.moveKey" :hash="commit.hash" :from="from" />
  </article>
</template>
