<script setup lang="ts">
import { useMenuStore } from "@/stores/menu";
import ContextMenu from "@/components/ui/ContextMenu.vue";

const menu = useMenuStore();
</script>

<template>
  <ContextMenu
    v-if="menu.current"
    :key="`${menu.current.x},${menu.current.y},${menu.current.title}`"
    :x="menu.current.x"
    :y="menu.current.y"
    :title="menu.current.title"
    :items="menu.current.items"
    :narrow="menu.current.narrow"
    @close="menu.close"
  />
</template>
