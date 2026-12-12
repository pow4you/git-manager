<script setup lang="ts">
// Box: About: version, git, and where settings, profiles and the undo log are kept.
import { onMounted } from "vue";
import { t } from "@/i18n";
import { useSettingsFormStore } from "@/stores/settingsForm";
import SectionTitle from "../fields/SectionTitle.vue";
import AboutList from "./AboutList.vue";

const form = useSettingsFormStore();
onMounted(form.loadAbout);
</script>

<template>
  <section>
    <SectionTitle>{{ t("settings.sections.about") }}</SectionTitle>
    <AboutList />
  </section>
</template>
