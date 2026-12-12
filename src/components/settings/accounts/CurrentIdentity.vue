<script setup lang="ts">
// Box: the name, email and GitHub account the repository uses now, and Sign in again.
import { t } from "@/i18n";
import { useGithubStore } from "@/stores/github";
import { useSettingsFormStore } from "@/stores/settingsForm";
import CardTitle from "./CardTitle.vue";
import IdentityList from "./IdentityList.vue";
import SignInAgainButton from "./SignInAgainButton.vue";

const form = useSettingsFormStore();
const github = useGithubStore();
</script>

<template>
  <section v-if="github.identity" class="current">
    <CardTitle>{{ t("settings.accounts.uses", { repo: form.repoName }) }}</CardTitle>
    <IdentityList />
    <SignInAgainButton />
  </section>
</template>
