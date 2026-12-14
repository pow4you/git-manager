<script setup lang="ts">
// Box: one tag: its name, and a mark when it is only here, only on the remote, or different there.
// Click shows its commit in History, right-click opens its menu.
import { computed } from "vue";
import { formatDate } from "@/api";
import { t } from "@/i18n";
import { openTagMenu } from "@/menus";
import { useHistoryStore } from "@/stores/history";
import { useRepoStore } from "@/stores/repo";
import { useNoticesStore } from "@/stores/notices";
import type { TagRow } from "@/stores/tags";
import { useTagsStore } from "@/stores/tags";
import RowName from "@/components/ui/RowName.vue";
import RowBadge from "./RowBadge.vue";
import SidebarRow from "./SidebarRow.vue";

const props = defineProps<{ row: TagRow }>();
const history = useHistoryStore();
const repo = useRepoStore();
const notices = useNoticesStore();
const tags = useTagsStore();

const mark = computed(() => {
  const remote = tags.mainRemote ?? "";
  switch (props.row.place) {
    case "local":
      return { text: t("sidebar.tag.localOnly"), title: t("sidebar.tag.localOnlyTitle", { remote }), tone: "local" as const };
    case "remote":
      return { text: t("sidebar.tag.remoteOnly"), title: t("sidebar.tag.remoteOnlyTitle", { remote }), tone: "remote" as const };
    case "differs":
      return { text: t("sidebar.tag.differs"), title: t("sidebar.tag.differsTitle", { remote }), tone: "warn" as const };
    default:
      return null;
  }
});

const title = computed(() => {
  const r = props.row;
  if (!r.hash) return r.name;
  return [r.name, `${r.hash.slice(0, 7)}, ${formatDate(r.date)}`, t(r.annotated ? "sidebar.tag.annotated" : "sidebar.tag.lightweight")].join("\n");
});

function show() {
  const hash = props.row.hash;
  if (!hash) return;
  if (repo.graph?.rows.some((r) => r.hash === hash)) history.selectAndReveal(hash);
  else notices.fail(t("history.olderThanLoaded", { branch: props.row.name }));
}
</script>

<template>
  <SidebarRow
    class="tag"
    :class="{ absent: !row.hash }"
    flat
    :title="title"
    @click="show"
    @contextmenu.prevent.stop="openTagMenu(row, $event.clientX, $event.clientY)"
  >
    <RowName>{{ row.name }}</RowName>
    <RowBadge v-if="mark" :tone="mark.tone" :title="mark.title">{{ mark.text }}</RowBadge>
  </SidebarRow>
</template>

<style scoped>
.absent .name {
  color: var(--text-muted);
}
</style>
