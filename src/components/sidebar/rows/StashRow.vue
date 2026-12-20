<script setup lang="ts">
// Box: one stash: its message and the branch it was made on. Click selects its row in History
// (its files and diff); right-click opens its menu.
import { computed } from "vue";
import type { Stash } from "@/api";
import { t } from "@/i18n";
import { openStashMenu } from "@/menus";
import RowName from "@/components/ui/RowName.vue";
import SidebarRow from "./SidebarRow.vue";
import { useHistoryVM } from "@/viewmodels/history";
import { relativeTime } from "@/format";

const props = defineProps<{ stash: Stash }>();
const history = useHistoryVM();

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
    <span class="shrink-0 max-w-[40%] truncate text-10 text-muted">{{ stash.branch ?? "" }}</span>
  </SidebarRow>
</template>
