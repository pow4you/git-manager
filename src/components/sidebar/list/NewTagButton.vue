<script setup lang="ts">
// Element: "+" in the Tags header: tags the checked-out commit.
import { computed } from "vue";
import { t } from "@/i18n";
import { useRepoStore } from "@/stores/repo";
import { useTagsStore } from "@/stores/tags";
import AddButton from "@/components/ui/AddButton.vue";

const repo = useRepoStore();
const tags = useTagsStore();
const head = computed(() => repo.branchInfo?.headHash ?? null);
</script>

<template>
  <AddButton :disabled="!head" :title="t('sidebar.newTag')" :label="t('sidebar.newTagLabel')" @click="head && tags.create(head)" />
</template>
