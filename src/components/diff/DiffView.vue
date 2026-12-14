<script setup lang="ts">
// Box: a file's diff: the bar with its path, then its sections (not staged and staged, or the
// commit's change) and their hunks. A work tree file stages lines and hunks; a commit's file is
// read-only.
import type { FileStatus } from "@/api";
import type { CommitFileRef } from "@/composables/useDiff";
import { provideDiff } from "@/composables/useDiff";
import DiffBar from "./bar/DiffBar.vue";
import ConflictNotice from "./ConflictNotice.vue";
import DiffSection from "./DiffSection.vue";
import EmptyNotice from "./EmptyNotice.vue";

const props = defineProps<{ file?: FileStatus | null; commit?: CommitFileRef | null; closable?: boolean }>();
const diff = provideDiff(() => props);
</script>

<template>
  <section class="diff" :class="{ busy: diff.busy, readonly: diff.readonly }">
    <DiffBar />
    <div class="scroll">
      <ConflictNotice />
      <EmptyNotice />
      <DiffSection v-for="sec in diff.sections" :key="sec.name" :name="sec.name" />
    </div>
  </section>
</template>

<style scoped>
.diff {
  display: flex;
  flex-direction: column;
  min-width: 0;
  min-height: 0;
}

.scroll {
  flex: 1;
  overflow: auto;
  padding-bottom: var(--s13);
}

.diff.busy .scroll {
  opacity: 0.7;
  cursor: progress;
}
</style>
