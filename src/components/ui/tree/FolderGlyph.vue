<script setup lang="ts">
// Element: a closed or an open folder, the same in every tree.
import { FolderIcon, FolderOpenIcon } from "lucide-vue-next";

defineProps<{ open: boolean }>();
</script>

<template>
  <component :is="open ? FolderOpenIcon : FolderIcon" class="shrink-0 text-muted" :size="14" aria-hidden="true" />
</template>
