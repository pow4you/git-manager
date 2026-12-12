<script setup lang="ts">
// Element: the file's path; the tooltip names the old path of a renamed file.
import { useDiff } from "@/composables/useDiff";

const diff = useDiff();
</script>

<template>
  <span
    class="path"
    :title="diff.source.commit?.oldPath ? `${diff.source.commit.oldPath} -> ${diff.path}` : diff.path"
    >{{ diff.path }}</span
  >
</template>

<style scoped>
.path {
  font-weight: 600;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
</style>
