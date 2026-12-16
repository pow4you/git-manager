<script setup lang="ts">
// Element: a closed or an open folder, the same in every tree.
import { FolderIcon, FolderOpenIcon } from "lucide-vue-next";

defineProps<{ open: boolean }>();
</script>

<template>
  <component :is="open ? FolderOpenIcon : FolderIcon" class="folder-icon" :size="14" aria-hidden="true" />
</template>

<style scoped>
.folder-icon {
  flex: none;
  color: var(--text-muted);
}
</style>
