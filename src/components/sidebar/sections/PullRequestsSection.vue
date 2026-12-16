<script setup lang="ts">
// Box: the Pull requests section (Merge requests on GitLab): every open request of the
// repository, also those from forks.
import { computed } from "vue";
import { t } from "@/i18n";
import { useGithubStore } from "@/stores/github";
import { filterList } from "@/stores/sidebar";
import { useSidebarSectionsStore } from "@/stores/sidebarSections";
import EmptyNote from "../list/EmptyNote.vue";
import PullRequestRow from "../rows/PullRequestRow.vue";
import SidebarSection from "./SidebarSection.vue";

const github = useGithubStore();
const sections = useSidebarSectionsStore();
const shown = computed(() =>
  filterList(sections.filter, github.status?.prs ?? [], (p) => `${github.words.sign}${p.number} ${p.title} ${p.head} ${p.author}`),
);
const gitlab = computed(() => github.status?.repo?.kind === "gitlab");
</script>

<template>
  <SidebarSection id="pulls" :title="t(gitlab ? 'sidebar.sections.merges' : 'sidebar.sections.pulls')" :count="shown.length">
    <PullRequestRow v-for="pr in shown" :key="pr.number" :pr="pr" />
    <EmptyNote v-if="shown.length === 0">
      {{ sections.filter.trim() ? t("sidebar.empty.noMatches") : t(gitlab ? "sidebar.empty.merges" : "sidebar.empty.pulls") }}
    </EmptyNote>
  </SidebarSection>
</template>
