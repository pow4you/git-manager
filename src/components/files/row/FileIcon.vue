<script setup lang="ts">
// Element: the icon of a file's type, or an empty space of the same size.
import { fileIcon } from "@/fileIcons";

defineProps<{ path: string }>();
const BOX = "flex-none w-[1rem] h-[1rem] mx-[-0.0625rem]";
</script>

<template>
  <img v-if="fileIcon(path)" :class="BOX" :src="fileIcon(path)!" alt="" width="16" height="16" />
  <span v-else :class="BOX" />
</template>
