<script setup lang="ts">
// Element: the uncommitted files as a tree; a click previews one below the graph.
import { computed } from "vue";
import { statusTitle, workTreeLetter } from "@/fileStatus";
import { useOperationsStore } from "@/stores/operations";
import { useRepositoriesVM } from "@/viewmodels/repositories";
import FileTree from "@/components/files/FileTree.vue";
import type { TreeFile } from "@/fileTree";
import { useHistoryVM } from "@/viewmodels/history";
import { useSyncVM } from "@/viewmodels/sync";

const history = useHistoryVM();
const operations = useOperationsStore();
const sync = useSyncVM();
const repos = useRepositoriesVM();

const files = computed<TreeFile[]>(() =>
  sync.files.map((f) => {
    const letter = workTreeLetter(f);
    return {
      path: f.path,
      status: letter,
      statusTitle: statusTitle(letter),
      lines: f.lines,
      title: f.oldPath ? `${f.oldPath} -> ${f.path}` : f.path,
      noOpen: f.worktree === "D",
    };
  }),
);

function preview(path: string) {
  const f = sync.files.find((x) => x.path === path);
  if (f) history.previewWorkTreeFile(f);
}
</script>

<template>
  <FileTree
    :files="files"
    :selected="history.workTreePreview"
    :state-key="`worktree:${repos.current?.path}`"
    openable
    @select="preview"
    @open="operations.openInIde"
  />
</template>
