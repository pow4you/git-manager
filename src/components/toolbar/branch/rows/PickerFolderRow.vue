<script setup lang="ts">
// Element: a folder of branches (`feat` for `feat/search`): a click folds it.
import ItemCount from "@/components/ui/ItemCount.vue";
import FolderLabel from "@/components/ui/tree/FolderLabel.vue";
import PickerRow from "./PickerRow.vue";

defineProps<{ label: string; path: string; count: number; depth: number; open: boolean; active: boolean }>();
</script>

<template>
  <PickerRow :depth="depth" :open="open" :active="active" :title="path" :aria-expanded="open">
    <FolderLabel :open="open">{{ label }}</FolderLabel>
    <ItemCount :count="count" />
  </PickerRow>
</template>
