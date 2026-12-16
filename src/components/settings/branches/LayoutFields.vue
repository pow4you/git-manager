<script setup lang="ts">
// Box: the branches of the chosen layout: the integration branch (the default branch, or one
// chosen); the testing and production branches, typed in, for environments; how long a work
// branch lasts (day, week or sprint, with today's name) and this period's branch for time-boxed,
// with a sprint's length and when sprint 1 started (both for custom); and which branches that
// protects.
import { computed } from "vue";
import type { Period } from "@/api";
import { t } from "@/i18n";
import { useRepoStore } from "@/stores/repo";
import { useSettingsFormStore } from "@/stores/settingsForm";
import SelectOption from "@/components/ui/SelectOption.vue";
import DraftInput from "../fields/DraftInput.vue";
import SettingHint from "../fields/SettingHint.vue";
import SettingRow from "../fields/SettingRow.vue";
import SettingSelect from "../fields/SettingSelect.vue";

const form = useSettingsFormStore();
const repo = useRepoStore();
const kind = computed(() => form.branching.layout.kind);
const env = computed(() => kind.value === "environments");
</script>

<template>
  <SettingRow :label="t('settings.branches.integration')">
    <SettingSelect
      :model-value="form.branching.layout.integration"
      @update:model-value="form.saveLayout({ integration: $event })"
    >
      <SelectOption value="">
        {{
          repo.branchInfo?.defaultBranch
            ? t("settings.branches.theDefaultNamed", { branch: repo.branchInfo.defaultBranch })
            : t("settings.branches.theDefault")
        }}
      </SelectOption>
      <SelectOption v-for="b in form.localBranches" :key="b" :value="b">{{ b }}</SelectOption>
    </SettingSelect>
  </SettingRow>
  <template v-if="kind === 'environments' || kind === 'custom'">
    <SettingRow :label="t('settings.branches.testing')">
      <DraftInput field="testing" mono :placeholder="env ? 'testing' : t('settings.branches.none')" />
    </SettingRow>
    <SettingRow :label="t('settings.branches.production')">
      <DraftInput field="production" mono :placeholder="env ? 'deploy/prod' : t('settings.branches.none')" />
      <SettingHint>{{ t("settings.branches.promoteHint") }}</SettingHint>
    </SettingRow>
  </template>
  <template v-if="kind === 'timeboxed' || kind === 'custom'">
    <SettingRow :label="t('settings.branches.period')">
      <SettingSelect
        :model-value="form.branching.layout.period || (kind === 'timeboxed' ? 'day' : '')"
        @update:model-value="form.setPeriod($event as Period)"
      >
        <SelectOption v-if="kind === 'custom'" value="">{{ t("settings.branches.periodNone") }}</SelectOption>
        <SelectOption value="day">{{ t("settings.branches.day", { name: form.periodExamples.day }) }}</SelectOption>
        <SelectOption value="week">{{ t("settings.branches.week", { name: form.periodExamples.week }) }}</SelectOption>
        <SelectOption value="sprint">{{ t("settings.branches.sprint", { name: form.periodExamples.sprint }) }}</SelectOption>
      </SettingSelect>
      <SettingHint v-if="form.roles?.currentPeriod">{{
        t("settings.branches.thisPeriod", { name: form.roles.currentPeriod })
      }}</SettingHint>
    </SettingRow>
    <template v-if="form.branching.layout.period === 'sprint'">
      <SettingRow :label="t('settings.branches.sprintLength')">
        <span>
          <DraftInput field="sprintDays" num min="1" max="90" placeholder="14" />
          {{ t("settings.branches.sprintDays") }}
        </span>
      </SettingRow>
      <SettingRow :label="t('settings.branches.sprintStart')">
        <DraftInput field="sprintStart" type="date" />
      </SettingRow>
    </template>
  </template>
  <SettingRow :label="t('settings.branches.protected')" div>
    <span class="font-mono text-12">{{ form.protectedList || t("settings.branches.none") }}</span>
    <SettingHint>{{ t("settings.branches.protectedHint") }}</SettingHint>
  </SettingRow>
</template>
