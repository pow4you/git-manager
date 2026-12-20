<script setup lang="ts">
// Element: the changed files as a tree with staging checkboxes; a click shows a file's diff.
import { computed } from "vue";
import { statusTitle, workTreeLetter } from "@/fileStatus";
import { useRepoStore } from "@/stores/repo";
import { useRepositoriesVM } from "@/viewmodels/repositories";
import FileTree from "@/components/files/FileTree.vue";
import type { TreeFile } from "@/fileTree";
import { useChangesVM } from "@/viewmodels/changes";

const changes = useChangesVM();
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
      check: changes.pending.get(f.path) ?? f.staged,
    };
  }),
);
</script>

<template>
  <FileTree
    :files="files"
    :selected="changes.selectedPath"
    :state-key="`changes:${repos.current?.path}`"
    checkable
    :busy="changes.busy"
    @select="changes.select($event)"
    @toggle="(items, stage) => changes.toggleFiles(items.map((i) => i.path), stage)"
  />
</template>
