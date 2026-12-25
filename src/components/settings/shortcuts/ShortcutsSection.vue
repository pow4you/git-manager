<script setup lang="ts">
// Box: Shortcuts: every keyboard shortcut and what it does, in groups. They cannot be changed.
import { t } from "@/i18n";
import type { ShortcutId } from "@/shortcuts";
import { SHORTCUT_IDS, shortcutLabel } from "@/shortcuts";
import SectionTitle from "../fields/SectionTitle.vue";
import SettingRow from "../fields/SettingRow.vue";
import SettingsGroup from "../fields/SettingsGroup.vue";

const GIT: ShortcutId[] = ["sync", "pull", "push", "commit", "stash", "newBranch"];
const FIND: ShortcutId[] = ["search", "branchPicker", "graphSearch", "selectHead"];
/** Everything else, so that a new one is never missing. */
const VIEW = SHORTCUT_IDS.filter((id) => !GIT.includes(id) && !FIND.includes(id));
const GROUPS = [
  { title: () => t("settings.shortcuts.git"), ids: GIT },
  { title: () => t("settings.shortcuts.find"), ids: FIND },
  { title: () => t("settings.shortcuts.view"), ids: VIEW },
];
</script>

<template>
  <section>
    <SectionTitle>{{ t("settings.sections.shortcuts") }}</SectionTitle>
    <SettingsGroup v-for="g in GROUPS" :key="g.ids[0]" :title="g.title()">
      <SettingRow v-for="id in g.ids" :key="id" :label="t(`settings.shortcuts.${id}`)" div>
        <kbd class="min-w-pill py-0 px-5 border border-border rounded-(--s5) bg-bg-subtle font-mono text-12 leading-line">{{ shortcutLabel(id) }}</kbd>
      </SettingRow>
    </SettingsGroup>
  </section>
</template>
