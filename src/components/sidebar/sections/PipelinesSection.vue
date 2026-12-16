<script setup lang="ts">
// Box: the Pipelines section: recent GitHub Actions runs or GitLab pipelines on the checked-out
// and the default branch, newest first.
import { computed } from "vue";
import { t } from "@/i18n";
import { useGithubStore } from "@/stores/github";
import { filterList } from "@/stores/sidebar";
import { useSidebarSectionsStore } from "@/stores/sidebarSections";
import EmptyNote from "../list/EmptyNote.vue";
import PipelineRow from "../rows/PipelineRow.vue";
import SidebarSection from "./SidebarSection.vue";

const github = useGithubStore();
const sections = useSidebarSectionsStore();
const shown = computed(() =>
  filterList(sections.filter, github.status?.pipelines ?? [], (p) => `${p.name} ${p.branch} #${p.number}`),
);
</script>

<template>
  <SidebarSection id="pipelines" :title="t('sidebar.sections.pipelines')" :count="shown.length">
    <PipelineRow v-for="run in shown" :key="run.id" :run="run" />
    <EmptyNote v-if="shown.length === 0">
      {{
        sections.filter.trim()
          ? t("sidebar.empty.noMatches")
          : github.status?.extrasError
            ? t("forge.extrasError", { error: github.status.extrasError })
            : t("sidebar.empty.pipelines")
      }}
    </EmptyNote>
  </SidebarSection>
</template>
