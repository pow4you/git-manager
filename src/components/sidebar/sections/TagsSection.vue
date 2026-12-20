<script setup lang="ts">
// Box: the Tags section: local tags by version, newest first, then tags only the remote has, each
// marked when it is only here or only there.
import { t } from "@/i18n";
import { useTagsVM } from "@/viewmodels/tags";
import EmptyNote from "../list/EmptyNote.vue";
import CheckTagsButton from "../list/CheckTagsButton.vue";
import TagRow from "../rows/TagRow.vue";
import SidebarSection from "./SidebarSection.vue";
import AddButton from "@/components/ui/AddButton.vue";

const tags = useTagsVM();
</script>

<template>
  <SidebarSection id="tags" :title="t('sidebar.sections.tags')" :count="tags.shown.length">
    <template #actions>
      <CheckTagsButton />
      <AddButton :disabled="!tags.head" :title="t('sidebar.newTag')" :label="t('sidebar.newTagLabel')" @click="tags.head && tags.create(tags.head)" />
    </template>
    <TagRow v-for="row in tags.shown" :key="row.name" :row="row" />
    <EmptyNote v-if="tags.shown.length === 0">
      {{ tags.filtering ? t("sidebar.empty.noMatches") : t("sidebar.empty.tags") }}
    </EmptyNote>
  </SidebarSection>
</template>
