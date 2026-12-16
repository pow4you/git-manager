<script setup lang="ts">
// Box: the Tags section: local tags by version, newest first, then tags only the remote has, each
// marked when it is only here or only there.
import { computed } from "vue";
import { t } from "@/i18n";
import { useRepoStore } from "@/stores/repo";
import { filterList } from "@/stores/sidebar";
import { useSidebarSectionsStore } from "@/stores/sidebarSections";
import { useTagsStore } from "@/stores/tags";
import EmptyNote from "../list/EmptyNote.vue";
import CheckTagsButton from "../list/CheckTagsButton.vue";
import TagRow from "../rows/TagRow.vue";
import SidebarSection from "./SidebarSection.vue";
import AddButton from "@/components/ui/AddButton.vue";

const tags = useTagsStore();
const sections = useSidebarSectionsStore();
const repo = useRepoStore();
/** The checked-out commit, which + tags. */
const head = computed(() => repo.branchInfo?.headHash ?? null);
const shown = computed(() => filterList(sections.filter, tags.rows, (r) => r.name));
</script>

<template>
  <SidebarSection id="tags" :title="t('sidebar.sections.tags')" :count="shown.length">
    <template #actions>
      <CheckTagsButton />
      <AddButton :disabled="!head" :title="t('sidebar.newTag')" :label="t('sidebar.newTagLabel')" @click="head && tags.create(head)" />
    </template>
    <TagRow v-for="row in shown" :key="row.name" :row="row" />
    <EmptyNote v-if="shown.length === 0">
      {{ sections.filter.trim() ? t("sidebar.empty.noMatches") : t("sidebar.empty.tags") }}
    </EmptyNote>
  </SidebarSection>
</template>
