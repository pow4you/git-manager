<script setup lang="ts">
// Element: how many branches a folded parent or folder holds.
import ItemCount from "@/components/ui/ItemCount.vue";

defineProps<{ count: number }>();
</script>

<template>
  <ItemCount :count="count" />
</template>
