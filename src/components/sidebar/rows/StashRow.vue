<script setup lang="ts">
// Box: one stash: its message and the branch it was made on. Click or right-click opens its menu.
import { computed } from "vue";
import type { Stash } from "@/api";
import { relativeTime } from "@/api";
import { t } from "@/i18n";
import { openStashMenu } from "@/menus";
import RowName from "./RowName.vue";
import SidebarRow from "./SidebarRow.vue";

const props = defineProps<{ stash: Stash }>();

const title = computed(() => {
  const s = props.stash;
  const when = relativeTime(s.time);
  return s.branch
    ? t("sidebar.stashTitleOn", { message: s.message, name: s.name, branch: s.branch, when })
    : t("sidebar.stashTitle", { message: s.message, name: s.name, when });
});
</script>

<template>
  <SidebarRow
    class="stash"
    :title="title"
    @click="openStashMenu(stash, $event.clientX, $event.clientY)"
    @contextmenu.prevent.stop="openStashMenu(stash, $event.clientX, $event.clientY)"
  >
    <RowName>{{ stash.message }}</RowName>
    <span class="when muted">{{ stash.branch ?? "" }}</span>
  </SidebarRow>
</template>

<style scoped>
.when {
  flex: none;
  max-width: 40%;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 0.6875rem;
}
</style>
