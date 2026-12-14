<script setup lang="ts">
// Box: local branches of one role (or all of them without a layout), as a tree.
import { computed } from "vue";
import type { MessageKey } from "@/i18n";
import { t } from "@/i18n";
import type { Role } from "@/layout";
import type { LocalSectionData } from "@/stores/sidebar";
import FolderRow from "../rows/FolderRow.vue";
import LocalBranchRow from "../rows/LocalBranchRow.vue";
import EmptyNote from "./EmptyNote.vue";
import NewBranchButton from "./NewBranchButton.vue";
import SectionHeader from "./SectionHeader.vue";
import SortButton from "./SortButton.vue";
import StartPeriodButton from "./StartPeriodButton.vue";

/** `first`: the top section, which holds the sort button. */
const props = defineProps<{ section: LocalSectionData; first: boolean }>();

const TITLES: Record<Role, MessageKey> = {
  production: "sidebar.sections.production",
  testing: "sidebar.sections.testing",
  integration: "sidebar.sections.integration",
  work: "sidebar.sections.work",
  feature: "sidebar.sections.feature",
};

const title = computed(() => t(props.section.role ? TITLES[props.section.role] : "sidebar.sections.local"));
const empty = computed(() =>
  t(props.section.role === "work" ? "sidebar.empty.work" : props.section.role === "feature" ? "sidebar.empty.feature" : "sidebar.empty.local"),
);
</script>

<template>
  <SectionHeader :title="title">
    <span class="actions">
      <SortButton v-if="first" />
      <StartPeriodButton v-if="section.role === 'work'" />
      <NewBranchButton v-if="section.role === null || section.role === 'feature'" />
    </span>
  </SectionHeader>
  <template v-for="row in section.rows" :key="row.key">
    <FolderRow v-if="row.kind === 'folder'" :row="row" />
    <LocalBranchRow v-else :row="row" :nested="section.nested" />
  </template>
  <EmptyNote v-if="section.branches.length === 0">{{ empty }}</EmptyNote>
</template>

<style scoped>
.actions {
  display: inline-flex;
  align-items: center;
  gap: var(--s2);
}
</style>
