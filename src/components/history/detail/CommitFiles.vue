<script setup lang="ts">
// Element: the files of a commit as a tree; a click previews one below the graph.
import { computed } from "vue";
import type { CommitDetail } from "@/api";
import { statusTitle } from "@/fileStatus";
import { useHistoryStore } from "@/stores/history";
import { useOperationsStore } from "@/stores/operations";
import { useRepositoriesVM } from "@/viewmodels/repositories";
import FileTree from "@/components/files/FileTree.vue";
import type { TreeFile } from "@/fileTree";

const props = defineProps<{ commit: CommitDetail }>();
const history = useHistoryStore();
const operations = useOperationsStore();
const repos = useRepositoriesVM();

const files = computed<TreeFile[]>(() =>
  props.commit.files.map((f) => ({
    path: f.path,
    status: f.status,
    statusTitle: statusTitle(f.status),
    lines: f.lines,
    title: f.oldPath ? `${f.oldPath} -> ${f.path}` : f.path,
    noOpen: f.status === "D",
  })),
);

function preview(path: string) {
  const f = props.commit.files.find((x) => x.path === path);
  if (f) history.previewFile(f);
}
</script>

<template>
  <FileTree
    :files="files"
    :selected="history.preview?.path ?? null"
    :state-key="`commit:${repos.current?.path}`"
    openable
    @select="preview"
    @open="operations.openInIde"
  />
</template>
