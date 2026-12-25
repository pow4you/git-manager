<script setup lang="ts">
// Box: Branches, for the open repository: the default branch; names for new branches (the pattern
// they follow, how many words of the message go into {name}, and example messages with the names the
// pattern makes from them); and the layout (which branches are protected and how work flows).
import { t } from "@/i18n";
import { nameExamples, validPattern } from "@/stores/settingsForm";
import DraftInput from "../fields/DraftInput.vue";
import SectionTitle from "../fields/SectionTitle.vue";
import SettingRow from "../fields/SettingRow.vue";
import SettingsGroup from "../fields/SettingsGroup.vue";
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
    <!-- Every setting here is for one repository. -->
    <SectionTitle :hint="form.repoName ? t('settings.branches.for', { repo: form.repoName }) : t('settings.branches.noRepo')">{{ t("settings.sections.branches") }}</SectionTitle>
    <template v-if="form.repoName">
      <SettingsGroup :title="t('settings.branches.layoutTitle')">
        <DefaultBranchRow />
        <LayoutRow />
        <LayoutFields v-if="form.branching.layout.kind" />
      </SettingsGroup>
      <SettingsGroup :title="t('settings.branches.names')">
        <SettingRow
          :label="t('settings.branches.pattern')"
          :hint="validPattern(form.drafts.pattern) ? t('settings.branches.patternHint') : t('settings.branches.patternInvalid')"
          :error="!validPattern(form.drafts.pattern)"
        >
          <DraftInput field="pattern" mono :placeholder="PLACEHOLDER" />
        </SettingRow>
        <SettingRow :label="t('settings.branches.words')">
          <DraftInput field="words" num min="1" max="8" />{{ t("settings.branches.wordsAfter") }}
        </SettingRow>
        <SettingRow :label="t('settings.branches.examples')" stacked>
          <ul class="examples m-0 p-0 list-none grid gap-5">
            <li v-for="(n, i) in form.previewNames" :key="i" class="flex gap-x-13 flex-wrap items-baseline">
              <span class="text-muted">{{ messages[i] }}</span> <span class="font-mono text-12">{{ n }}</span>
            </li>
          </ul>
        </SettingRow>
      </SettingsGroup>
    </template>
  </section>
</template>
