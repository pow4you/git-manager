<script setup lang="ts">
// Element: a commit's subject, with a small ↩ when the message has a body; on the work tree row,
// the operation in progress or the size of the uncommitted changes.
import { computed } from "vue";
import { CornerDownLeft } from "lucide-vue-next";
import type { Row } from "@/api";
import { WORK_TREE } from "@/api";
import { t } from "@/i18n";
import { useOperationsStore } from "@/stores/operations";
import { useRepoStore } from "@/stores/repo";

const props = defineProps<{ row: Row }>();
const operations = useOperationsStore();
const repo = useRepoStore();

const workTreeLabel = computed(() => {
  if (repo.opBlocked) return operations.title;
  let added = 0;
  let deleted = 0;
  for (const f of repo.files) {
    if (!f.lines || f.lines.binary) continue;
    added += f.lines.added;
    deleted += f.lines.deleted;
  }
  return t("history.workTree", { added, deleted }, repo.files.length);
});
const text = computed(() => (props.row.hash === WORK_TREE ? workTreeLabel.value || props.row.subject : props.row.subject));
</script>

<template>
  <span class="text-wrap">
    <span class="text">{{ text }}</span>
    <CornerDownLeft v-if="row.hasBody" class="body-mark" :size="11" :title="t('history.graph.hasBody')" />
  </span>
</template>

<style scoped>
.text-wrap {
  display: inline-flex;
  align-items: center;
  gap: var(--s5);
  min-width: 0;
}

.text {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.body-mark {
  flex: none;
  color: var(--text-muted);
}
</style>
