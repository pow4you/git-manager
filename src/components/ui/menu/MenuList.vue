<script setup lang="ts">
// Box: the items of a context menu or of one of its submenus, with their separators.
import { DropdownMenuSeparator } from "reka-ui";
import { computed } from "vue";
import type { MenuEntry } from "@/menus/types";
import MenuRow from "./MenuRow.vue";

const props = defineProps<{ items: MenuEntry[] }>();
/** Some item has an icon or is a choice, so every item keeps room for one. */
const lead = computed(() => props.items.some((i) => i !== "separator" && (i.icon !== undefined || i.checked !== undefined)));
</script>

<template>
  <template v-for="(item, i) in items" :key="i">
    <DropdownMenuSeparator v-if="item === 'separator'" class="h-px m-5 bg-border" />
    <MenuRow v-else :item="item" :lead="lead" />
  </template>
</template>
