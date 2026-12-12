<script setup lang="ts">
// Element: the icon of a file's type, or an empty space of the same size.
import { fileIcon } from "@/fileIcons";

defineProps<{ path: string }>();
</script>

<template>
  <img v-if="fileIcon(path)" class="file-icon" :src="fileIcon(path)!" alt="" width="16" height="16" />
  <span v-else class="file-icon" />
</template>

<style scoped>
.file-icon {
  flex: none;
  width: 1rem;
  height: 1rem;
  margin: 0 -0.0625rem;
}
</style>
