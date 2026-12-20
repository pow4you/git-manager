<script setup lang="ts">
// Element: the uncommitted files as a tree; a click previews one below the graph.
import { computed } from "vue";
import { statusTitle, workTreeLetter } from "@/fileStatus";
import { useHistoryStore } from "@/stores/history";
import { useOperationsStore } from "@/stores/operations";
import { useRepoStore } from "@/stores/repo";
import { useRepositoriesVM } from "@/viewmodels/repositories";
import FileTree from "@/components/files/FileTree.vue";
import type { TreeFile } from "@/fileTree";

const history = useHistoryStore();
const operations = useOperationsStore();
const repo = useRepoStore();
const repos = useRepositoriesVM();

const files = computed<TreeFile[]>(() =>
  repo.files.map((f) => {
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
  const f = repo.files.find((x) => x.path === path);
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
