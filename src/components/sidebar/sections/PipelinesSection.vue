<script setup lang="ts">
// Box: the Pipelines section: recent GitHub Actions runs or GitLab pipelines on the checked-out
// and the default branch, newest first.
import { computed } from "vue";
import { t } from "@/i18n";
import { useForgeStore } from "@/stores/forge";
import { filterList } from "@/stores/sidebar";
import { useSidebarSectionsStore } from "@/stores/sidebarSections";
import EmptyNote from "../list/EmptyNote.vue";
import PipelineRow from "../rows/PipelineRow.vue";
import SidebarSection from "./SidebarSection.vue";

const forge = useForgeStore();
const sections = useSidebarSectionsStore();
const shown = computed(() =>
  filterList(sections.filter, forge.status?.pipelines ?? [], (p) => `${p.name} ${p.branch} #${p.number}`),
);
</script>

<template>
  <SidebarSection id="pipelines" :title="t('sidebar.sections.pipelines')" :count="shown.length">
    <PipelineRow v-for="run in shown" :key="run.id" :run="run" />
    <EmptyNote v-if="shown.length === 0">
      {{
        sections.filter.trim()
          ? t("sidebar.empty.noMatches")
          : forge.status?.extrasError
            ? t("forge.extrasError", { error: forge.status.extrasError })
            : t("sidebar.empty.pipelines")
      }}
    </EmptyNote>
  </SidebarSection>
</template>
