<script setup lang="ts">
// Box: the Pipelines section: recent GitHub Actions runs or GitLab pipelines on the checked-out
// and the default branch, newest first. ▷ runs one; + makes a new one (on the web, or as a file).
import { PlayIcon } from "@lucide/vue";
import { t } from "@/i18n";
import { openNewPipelineMenu } from "@/menus/pipelines";
import { useForgeVM } from "@/viewmodels/forge";
import EmptyNote from "../list/EmptyNote.vue";
import PipelineRow from "../rows/PipelineRow.vue";
import SidebarSection from "./SidebarSection.vue";
import AddButton from "@/components/ui/AddButton.vue";
import IconButton from "@/components/ui/IconButton.vue";

const forge = useForgeVM();

function openAdd(e: MouseEvent) {
  const box = (e.currentTarget as HTMLElement).getBoundingClientRect();
  void openNewPipelineMenu(box.left, box.bottom + 4);
}
</script>

<template>
  <SidebarSection id="pipelines" :title="t('sidebar.sections.pipelines')" :count="forge.shownPipelines.length">
    <template v-if="forge.status?.repo" #actions>
      <IconButton class="size-21" :title="t('sidebar.runPipeline')" @click="forge.openRunPipeline()">
        <PlayIcon :size="13" aria-hidden="true" />
      </IconButton>
      <AddButton :title="t('sidebar.newPipeline')" :label="t('sidebar.newPipeline')" @click="openAdd" />
    </template>
    <PipelineRow v-for="run in forge.shownPipelines" :key="run.id" :run="run" />
    <EmptyNote v-if="forge.shownPipelines.length === 0">
      {{
        forge.filtering
          ? t("sidebar.empty.noMatches")
          : forge.status?.extrasError
            ? t("forge.extrasError", { error: forge.status.extrasError })
            : t("sidebar.empty.pipelines")
      }}
    </EmptyNote>
  </SidebarSection>
</template>
