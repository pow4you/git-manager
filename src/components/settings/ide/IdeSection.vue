<script setup lang="ts">
// Box: IDE: the default for all repositories, the one for this repository, a test, and the IDEs
// found on this computer.
import { onMounted } from "vue";
import { t } from "@/i18n";
import { useSettingsFormStore } from "@/stores/settingsForm";
import SectionTitle from "../fields/SectionTitle.vue";
import SubTitle from "../fields/SubTitle.vue";
import FoundIdes from "./FoundIdes.vue";
import GlobalIdeBlock from "./GlobalIdeBlock.vue";
import RepoIdeBlock from "./RepoIdeBlock.vue";
import ScanButton from "./ScanButton.vue";
import TestIdeButton from "./TestIdeButton.vue";

const form = useSettingsFormStore();
onMounted(() => form.scan(false));
</script>

<template>
  <section>
    <SectionTitle>{{ t("settings.sections.ide") }}</SectionTitle>
    <p class="muted">{{ t("settings.ide.intro") }}</p>
    <GlobalIdeBlock />
    <RepoIdeBlock />
    <div class="test">
      <TestIdeButton />
      <ScanButton />
    </div>
    <SubTitle>{{ t("settings.ide.found") }}</SubTitle>
    <FoundIdes />
  </section>
</template>

<style scoped>
.test {
  display: flex;
  gap: var(--s8);
  margin: var(--s13) 0;
}
</style>
