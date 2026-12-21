<script setup lang="ts">
// Box: one tag: its name, and a mark when it is only here, only on the remote, or different there.
// Click shows its commit in History, right-click opens its menu.
import { computed } from "vue";
import { openTagMenu } from "@/menus";
import type { TagRow } from "@/stores/tags";
import { useTagsVM } from "@/viewmodels/tags";
import RowName from "@/components/ui/RowName.vue";
import RowBadge from "./RowBadge.vue";
import SidebarRow from "./SidebarRow.vue";

const props = defineProps<{ row: TagRow }>();
const tags = useTagsVM();
const mark = computed(() => tags.mark(props.row));
const title = computed(() => tags.title(props.row));
</script>

<template>
  <SidebarRow
    class="tag"
    flat
    :title="title"
    @click="tags.show(row)"
    @contextmenu.prevent.stop="openTagMenu(row, $event.clientX, $event.clientY)"
  >
    <RowName :class="{ 'text-muted': !row.hash }">{{ row.name }}</RowName>
    <RowBadge v-if="mark" :tone="mark.tone" :title="mark.title">{{ mark.text }}</RowBadge>
  </SidebarRow>
</template>
