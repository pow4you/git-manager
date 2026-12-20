<script setup lang="ts">
// Box: Branches, for the open repository: the default branch; names for new branches (the pattern
// they follow and what its placeholders mean or why it is not valid, how many words of the message
// go into {name}, and example messages with the names the pattern makes from them); and the layout
// (which branches are protected and how work flows between them).
import { t } from "@/i18n";
import { nameExamples, validPattern } from "@/stores/settingsForm";
import DraftInput from "../fields/DraftInput.vue";
import SectionTitle from "../fields/SectionTitle.vue";
import SettingHint from "../fields/SettingHint.vue";
import SettingNote from "../fields/SettingNote.vue";
import SettingRow from "../fields/SettingRow.vue";
import SubTitle from "../fields/SubTitle.vue";
import DefaultBranchRow from "./DefaultBranchRow.vue";
import LayoutFields from "./LayoutFields.vue";
import LayoutRow from "./LayoutRow.vue";
import { useAppVM } from "@/viewmodels/app";

const form = useAppVM().form;
const messages = nameExamples();
const PLACEHOLDER = "{type}/{name}";
</script>

<template>
  <section>
    <SectionTitle>{{ t("settings.sections.branches") }}</SectionTitle>
    <!-- Every setting here is for one repository. -->
    <p v-if="!form.repoName" class="text-muted">{{ t("settings.branches.noRepo") }}</p>
    <template v-else>
      <p class="text-muted">{{ t("settings.branches.for", { repo: form.repoName }) }}</p>
      <DefaultBranchRow />

      <SubTitle>{{ t("settings.branches.names") }}</SubTitle>
      <SettingRow :label="t('settings.branches.pattern')">
        <DraftInput field="pattern" mono :placeholder="PLACEHOLDER" />
        <SettingHint v-if="!validPattern(form.drafts.pattern)" error>{{ t("settings.branches.patternInvalid") }}</SettingHint>
        <SettingHint v-else>{{ t("settings.branches.patternHint") }}</SettingHint>
      </SettingRow>
      <SettingRow :label="t('settings.branches.words')">
        <span>
          {{ t("settings.branches.wordsBefore") }}
          <DraftInput field="words" num min="1" max="8" />
          {{ t("settings.branches.wordsAfter") }}
        </span>
      </SettingRow>
      <SettingRow :label="t('settings.branches.examples')" div>
        <ul class="examples m-0 p-0 list-none grid gap-2">
          <li v-for="(n, i) in form.previewNames" :key="i" class="flex gap-8 flex-wrap">
            <span class="text-muted">{{ messages[i] }}</span> <span class="font-mono text-12">{{ n }}</span>
          </li>
        </ul>
      </SettingRow>
      <SettingNote>{{ t("settings.branches.usedBy") }}</SettingNote>

      <SubTitle>{{ t("settings.branches.layoutTitle") }}</SubTitle>
      <LayoutRow />
      <LayoutFields v-if="form.branching.layout.kind" />
    </template>
  </section>
</template>
