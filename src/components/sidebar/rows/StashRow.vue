<script setup lang="ts">
// Box: one stash: its message and the branch it was made on. Click selects its row in History
// (its files and diff); right-click opens its menu.
import { computed } from "vue";
import type { Stash } from "@/api";
import { relativeTime } from "@/api";
import { t } from "@/i18n";
import { openStashMenu } from "@/menus";
import { useHistoryStore } from "@/stores/history";
import RowName from "@/components/ui/RowName.vue";
import SidebarRow from "./SidebarRow.vue";

const props = defineProps<{ stash: Stash }>();
const history = useHistoryStore();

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
    flat
    :title="title"
    @click="history.showStash(stash.hash)"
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
  font-size: var(--fs-xs);
}
</style>
