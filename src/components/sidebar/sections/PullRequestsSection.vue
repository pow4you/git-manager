<script setup lang="ts">
// Box: the Pull requests section (Merge requests on GitLab): every open request of the
// repository, also those from forks. + opens one for the checked-out branch.
import { computed } from "vue";
import { t } from "@/i18n";
import { useForgeVM } from "@/viewmodels/forge";
import EmptyNote from "../list/EmptyNote.vue";
import PullRequestRow from "../rows/PullRequestRow.vue";
import SidebarSection from "./SidebarSection.vue";
import AddButton from "@/components/ui/AddButton.vue";

const forge = useForgeVM();
const gitlab = computed(() => forge.status?.repo?.kind === "gitlab");

</script>

<template>
  <SidebarSection id="pulls" :title="t(gitlab ? 'sidebar.sections.merges' : 'sidebar.sections.pulls')" :count="forge.shownRequests.length">
    <template v-if="forge.status?.repo" #actions>
      <AddButton
        :disabled="!!forge.requestBlocked"
        :title="forge.requestBlocked ?? t('sidebar.newRequest', { ...forge.words, branch: forge.requestHead ?? '' })"
        :label="t('sidebar.newRequestLabel', { ...forge.words })"
        @click="forge.requestHead && forge.newRequest(forge.requestHead)"
      />
    </template>
    <PullRequestRow v-for="pr in forge.shownRequests" :key="pr.number" :pr="pr" />
    <EmptyNote v-if="forge.shownRequests.length === 0">
      {{ forge.filtering ? t("sidebar.empty.noMatches") : t(gitlab ? "sidebar.empty.merges" : "sidebar.empty.pulls") }}
    </EmptyNote>
  </SidebarSection>
</template>
