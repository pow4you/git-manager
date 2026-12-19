<script setup lang="ts">
// Element: the icon of a file's type, or an empty space of the same size.
import { fileIcon } from "@/fileIcons";

defineProps<{ path: string }>();
const BOX = "flex-none w-pill h-pill -mx-px";
</script>

<template>
  <img v-if="fileIcon(path)" :class="BOX" :src="fileIcon(path)!" alt="" width="16" height="16" />
  <span v-else :class="BOX" />
</template>
