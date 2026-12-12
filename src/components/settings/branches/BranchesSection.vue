<script setup lang="ts">
// Box: Branches, for the open repository: the default branch, names for new branches, and the
// layout (which branches are protected and how work flows between them).
import { t } from "@/i18n";
import { useSettingsFormStore } from "@/stores/settingsForm";
import SectionTitle from "../fields/SectionTitle.vue";
import SettingNote from "../fields/SettingNote.vue";
import SubTitle from "../fields/SubTitle.vue";
import DefaultBranchRow from "./DefaultBranchRow.vue";
import ExamplesRow from "./ExamplesRow.vue";
import LayoutFields from "./LayoutFields.vue";
import LayoutRow from "./LayoutRow.vue";
import PatternRow from "./PatternRow.vue";
import WordsRow from "./WordsRow.vue";

const form = useSettingsFormStore();
</script>

<template>
  <section>
    <SectionTitle>{{ t("settings.sections.branches") }}</SectionTitle>
    <p class="muted">{{ t("settings.branches.for", { repo: form.repoName }) }}</p>
    <DefaultBranchRow />

    <SubTitle>{{ t("settings.branches.names") }}</SubTitle>
    <PatternRow />
    <WordsRow />
    <ExamplesRow />
    <SettingNote>{{ t("settings.branches.usedBy") }}</SettingNote>

    <SubTitle>{{ t("settings.branches.layoutTitle") }}</SubTitle>
    <LayoutRow />
    <LayoutFields v-if="form.branching.layout.kind" />
  </section>
</template>
