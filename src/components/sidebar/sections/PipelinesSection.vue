<script setup lang="ts">
// Box: the Pipelines section: recent GitHub Actions runs or GitLab pipelines on the checked-out
// and the default branch, newest first. ▷ runs one; + makes a new one (on the web, or as a file).
import { PlayIcon } from "@lucide/vue";
import { computed } from "vue";
import { t } from "@/i18n";
import { openNewPipelineMenu } from "@/menus/pipelines";
import { useDialogsStore } from "@/stores/dialogs";
import { useForgeStore } from "@/stores/forge";
import { filterList } from "@/stores/sidebar";
import { useSidebarSectionsStore } from "@/stores/sidebarSections";
import EmptyNote from "../list/EmptyNote.vue";
import PipelineRow from "../rows/PipelineRow.vue";
import SidebarSection from "./SidebarSection.vue";
import AddButton from "@/components/ui/AddButton.vue";
import IconButton from "@/components/ui/IconButton.vue";

const forge = useForgeStore();
const sections = useSidebarSectionsStore();
const dialogs = useDialogsStore();

function openAdd(e: MouseEvent) {
  const box = (e.currentTarget as HTMLElement).getBoundingClientRect();
  void openNewPipelineMenu(box.left, box.bottom + 4);
}
const shown = computed(() =>
  filterList(sections.filter, forge.status?.pipelines ?? [], (p) => `${p.name} ${p.branch} #${p.number}`),
);
</script>

<template>
  <SidebarSection id="pipelines" :title="t('sidebar.sections.pipelines')" :count="shown.length">
    <template v-if="forge.status?.repo" #actions>
      <IconButton class="size-21" :title="t('sidebar.runPipeline')" @click="dialogs.open('runPipeline')">
        <PlayIcon :size="13" aria-hidden="true" />
      </IconButton>
      <AddButton :title="t('sidebar.newPipeline')" :label="t('sidebar.newPipeline')" @click="openAdd" />
    </template>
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
