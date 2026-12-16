<script setup lang="ts">
// Box: Accounts: what a profile is, what the repository uses now, the profiles, adding a GitHub
// account, the profile being edited, and what the last profile action did or why it failed.
import { onMounted } from "vue";
import { t } from "@/i18n";
import { useProfilesStore } from "@/stores/profiles";
import SectionTitle from "../fields/SectionTitle.vue";
import CurrentIdentity from "./CurrentIdentity.vue";
import ProfileForm from "./ProfileForm.vue";
import ProfilesList from "./ProfilesList.vue";

const profiles = useProfilesStore();
onMounted(profiles.start);
</script>

<template>
  <section>
    <SectionTitle>{{ t("settings.sections.accounts") }}</SectionTitle>
    <p class="m-0 pb-5 text-muted">{{ t("settings.accounts.intro") }}</p>
    <div class="pb-13">
      <CurrentIdentity />
      <ProfilesList />
      <ProfileForm />
    </div>
    <p v-if="profiles.info" class="m-0 pb-8 whitespace-pre-wrap select-text">{{ profiles.info }}</p>
    <p v-if="profiles.error" class="m-0 pb-8 whitespace-pre-wrap select-text text-danger">{{ profiles.error }}</p>
  </section>
</template>
