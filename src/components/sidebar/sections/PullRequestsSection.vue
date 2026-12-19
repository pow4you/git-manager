<script setup lang="ts">
// Box: the Pull requests section (Merge requests on GitLab): every open request of the
// repository, also those from forks. + opens one for the checked-out branch.
import { computed } from "vue";
import { t } from "@/i18n";
import { useDialogsStore } from "@/stores/dialogs";
import { useForgeStore } from "@/stores/forge";
import { useRepoStore } from "@/stores/repo";
import { filterList } from "@/stores/sidebar";
import { useSidebarSectionsStore } from "@/stores/sidebarSections";
import EmptyNote from "../list/EmptyNote.vue";
import PullRequestRow from "../rows/PullRequestRow.vue";
import SidebarSection from "./SidebarSection.vue";
import AddButton from "@/components/ui/AddButton.vue";

const forge = useForgeStore();
const sections = useSidebarSectionsStore();
const shown = computed(() =>
  filterList(sections.filter, forge.status?.prs ?? [], (p) => `${forge.words.sign}${p.number} ${p.title} ${p.head} ${p.author}`),
);
const gitlab = computed(() => forge.status?.repo?.kind === "gitlab");

const repo = useRepoStore();
const dialogs = useDialogsStore();
const head = computed(() => repo.branchInfo?.head ?? null);
/** Why the checked-out branch cannot get a new request, else null. */
const blocked = computed(() => {
  const b = head.value;
  if (!b) return t("sidebar.requestNoBranch");
  if (b === repo.branchInfo?.defaultBranch) return t("sidebar.requestOnDefault", { branch: b });
  const pr = forge.status?.prs.find((p) => p.head === b);
  return pr ? t("sidebar.requestExists", { branch: b, sign: forge.words.sign, number: pr.number }) : null;
});
</script>

<template>
  <SidebarSection id="pulls" :title="t(gitlab ? 'sidebar.sections.merges' : 'sidebar.sections.pulls')" :count="shown.length">
    <template v-if="forge.status?.repo" #actions>
      <AddButton
        :disabled="!!blocked"
        :title="blocked ?? t('sidebar.newRequest', { ...forge.words, branch: head ?? '' })"
        :label="t('sidebar.newRequestLabel', { ...forge.words })"
        @click="head && dialogs.open('createPr', { branch: head })"
      />
    </template>
    <PullRequestRow v-for="pr in shown" :key="pr.number" :pr="pr" />
    <EmptyNote v-if="shown.length === 0">
      {{ sections.filter.trim() ? t("sidebar.empty.noMatches") : t(gitlab ? "sidebar.empty.merges" : "sidebar.empty.pulls") }}
    </EmptyNote>
  </SidebarSection>
</template>
