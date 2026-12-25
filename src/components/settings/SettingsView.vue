<script setup lang="ts">
// Box: Settings: the section list on the left; on the right, unsaved changes when closing was
// tried, how the last IDE test or scan went, and the sections (all mounted, one shown).
import { onMounted } from "vue";
import { t } from "@/i18n";
import type { SettingsSection } from "@/stores/ui";
import { useUiStore } from "@/stores/ui";
import Button from "@/components/ui/Button.vue";
import AboutSection from "./about/AboutSection.vue";
import AccessibilitySection from "./accessibility/AccessibilitySection.vue";
import AccountsSection from "./accounts/AccountsSection.vue";
import AppearanceSection from "./appearance/AppearanceSection.vue";
import BranchesSection from "./branches/BranchesSection.vue";
import GeneralSection from "./general/GeneralSection.vue";
import HelpSection from "./help/HelpSection.vue";
import IdeSection from "./ide/IdeSection.vue";
import ShortcutsSection from "./shortcuts/ShortcutsSection.vue";
import UpdatesSection from "./updates/UpdatesSection.vue";
import UnsavedChanges from "./UnsavedChanges.vue";
import { useAppVM } from "@/viewmodels/app";

const form = useAppVM().form;
const ui = useUiStore();
const SECTIONS: SettingsSection[] = ["general", "appearance", "accessibility", "accounts", "branches", "ide", "shortcuts", "updates", "help", "about"];

onMounted(form.start);
</script>

<template>
  <div class="settings grid grid-cols-[calc(10rem*var(--text-scale))_minmax(0,1fr)] min-h-0">
    <nav class="flex flex-col gap-2 py-13 px-8 border-r border-border">
      <Button
        v-for="s in SECTIONS"
        :key="s"
        variant="tab"
        :active="ui.settingsSection === s"
        class="justify-start"
        @click="ui.settingsSection = s"
      >
        {{ t(`settings.sections.${s}`) }}
      </Button>
    </nav>
    <!-- The whole pane scrolls, so its bar is at the edge of the window. -->
    <div class="overflow-auto">
      <div class="max-w-[48.5rem] pt-13 px-21 pb-21">
        <UnsavedChanges />
        <p
          v-if="form.message"
          class="py-5 px-8 rounded-8 select-text"
          :class="form.message.error ? 'text-danger bg-diff-del' : 'bg-diff-add'"
        >
          {{ form.message.text }}
        </p>
        <GeneralSection v-show="ui.settingsSection === 'general'" />
        <AppearanceSection v-show="ui.settingsSection === 'appearance'" />
        <AccessibilitySection v-show="ui.settingsSection === 'accessibility'" />
        <BranchesSection v-show="ui.settingsSection === 'branches'" />
        <IdeSection v-show="ui.settingsSection === 'ide'" />
        <AccountsSection v-show="ui.settingsSection === 'accounts'" />
        <UpdatesSection v-show="ui.settingsSection === 'updates'" />
        <ShortcutsSection v-show="ui.settingsSection === 'shortcuts'" />
        <HelpSection v-show="ui.settingsSection === 'help'" />
        <AboutSection v-show="ui.settingsSection === 'about'" />
      </div>
    </div>
  </div>
</template>
