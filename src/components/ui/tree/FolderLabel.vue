<script setup lang="ts">
// Element: a folder's icon and its muted name, the same in every tree.
import RowName from "../RowName.vue";
import FolderGlyph from "./FolderGlyph.vue";

defineProps<{ open: boolean }>();
</script>

<template>
  <FolderGlyph :open="open" />
  <RowName class="folder-name"><slot /></RowName>
</template>

<style scoped>
.folder-name {
  color: var(--text-muted);
}
</style>
