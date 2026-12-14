<script setup lang="ts">
// Box: Accounts: what a profile is, what the repository uses now, the profiles, adding a GitHub
// account, and the profile being edited.
import { onMounted } from "vue";
import { t } from "@/i18n";
import { useProfilesStore } from "@/stores/profiles";
import SectionTitle from "../fields/SectionTitle.vue";
import CurrentIdentity from "./CurrentIdentity.vue";
import ProfileForm from "./ProfileForm.vue";
import ProfilesFeedback from "./ProfilesFeedback.vue";
import ProfilesList from "./ProfilesList.vue";

const profiles = useProfilesStore();
onMounted(profiles.start);
</script>

<template>
  <section>
    <SectionTitle>{{ t("settings.sections.accounts") }}</SectionTitle>
    <p class="intro muted">{{ t("settings.accounts.intro") }}</p>
    <div class="body">
      <CurrentIdentity />
      <ProfilesList />
      <ProfileForm />
    </div>
    <ProfilesFeedback />
  </section>
</template>

<style scoped>
.intro {
  margin: 0;
  padding: 0 0 var(--s5);
}

.body {
  padding: 0 0 var(--s13);
}
</style>
