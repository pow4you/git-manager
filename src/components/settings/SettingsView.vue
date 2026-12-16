<script setup lang="ts">
// Box: Settings: the section list on the left; on the right, unsaved changes when closing was
// tried, the last message, and the sections (all mounted, one shown).
import { onMounted } from "vue";
import { useSettingsFormStore } from "@/stores/settingsForm";
import { useUiStore } from "@/stores/ui";
import AboutSection from "./about/AboutSection.vue";
import AccountsSection from "./accounts/AccountsSection.vue";
import BranchesSection from "./branches/BranchesSection.vue";
import GeneralSection from "./general/GeneralSection.vue";
import IdeSection from "./ide/IdeSection.vue";
import SectionNav from "./nav/SectionNav.vue";
import ShortcutsSection from "./shortcuts/ShortcutsSection.vue";
import SettingsMessage from "./SettingsMessage.vue";
import UnsavedChanges from "./UnsavedChanges.vue";

const form = useSettingsFormStore();
const ui = useUiStore();

onMounted(form.start);
</script>

<template>
  <div class="settings">
    <SectionNav />
    <div class="content">
      <UnsavedChanges />
      <SettingsMessage />
      <GeneralSection v-show="ui.settingsSection === 'general'" />
      <BranchesSection v-show="ui.settingsSection === 'branches'" />
      <IdeSection v-show="ui.settingsSection === 'ide'" />
      <AccountsSection v-show="ui.settingsSection === 'accounts'" />
      <ShortcutsSection v-show="ui.settingsSection === 'shortcuts'" />
      <AboutSection v-show="ui.settingsSection === 'about'" />
    </div>
  </div>
</template>

<style scoped>
.settings {
  display: grid;
  grid-template-columns: 10rem minmax(0, 1fr);
  min-height: 0;
}

.content {
  overflow: auto;
  padding: var(--s13) var(--s21) var(--s21);
  max-width: 47.5rem;
}
</style>
