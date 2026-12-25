<script setup lang="ts">
// Element: a commit's subject, with a small ↩ when the message has a body; on the work tree row,
// the operation in progress or the size of the uncommitted changes; on another worktree's row, its
// folder and how many changes it has.
import { computed } from "vue";
import { CornerDownLeft } from "@lucide/vue";
import type { Row } from "@/api";
import { WORK_TREE } from "@/viewmodels/history";
import { t } from "@/i18n";
import { useSyncVM } from "@/viewmodels/sync";
import { useRewriteVM } from "@/viewmodels/rewrite";

const props = defineProps<{ row: Row }>();
const rewrite = useRewriteVM();
const sync = useSyncVM();

const workTreeLabel = computed(() => {
  if (rewrite.opBlocked) return rewrite.title;
  let added = 0;
  let deleted = 0;
  // A very long new file is not counted to its end: "+5000+", as in the file list.
  let capped = false;
  for (const f of sync.files) {
    if (!f.lines || f.lines.binary) continue;
    added += f.lines.added;
    deleted += f.lines.deleted;
    capped ||= f.lines.capped;
  }
  return t("history.workTree", { added: capped ? `${added}+` : added, deleted }, sync.files.length);
});
const text = computed(() => {
  const other = props.row.worktree;
  if (other) return t("history.otherWorktree", { name: other.name, n: other.changes }, other.changes);
  return props.row.hash === WORK_TREE ? workTreeLabel.value || props.row.subject : props.row.subject;
});
</script>

<template>
  <span class="inline-flex items-center gap-5 min-w-0 truncate">
    <span class="text truncate">{{ text }}</span>
    <CornerDownLeft v-if="row.hasBody" class="body-mark flex-none text-muted" :size="11" :title="t('history.graph.hasBody')" />
  </span>
</template>
