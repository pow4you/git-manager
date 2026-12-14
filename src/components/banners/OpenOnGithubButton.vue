<script setup lang="ts">
// Element: opens the page the notice is about (a pull or merge request, a new repository) on its forge.
import { t } from "@/i18n";
import { useGithubStore } from "@/stores/github";
import { useNoticesStore } from "@/stores/notices";

const github = useGithubStore();
const notices = useNoticesStore();
</script>

<template>
  <button v-if="notices.url" class="link" @click="github.open(notices.url)">{{ t("banners.openOnGithub", { forge: notices.url.includes("gitlab") ? "GitLab" : github.words.forge }) }}</button>
</template>
