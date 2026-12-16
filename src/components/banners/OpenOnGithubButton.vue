<script setup lang="ts">
// Element: opens the page the notice is about (a pull or merge request, a new repository) on its forge.
import { t } from "@/i18n";
import { useGithubStore } from "@/stores/github";
import { useNoticesStore } from "@/stores/notices";
import Button from "@/components/ui/Button.vue";

const github = useGithubStore();
const notices = useNoticesStore();
</script>

<template>
  <Button v-if="notices.url" variant="link" @click="github.open(notices.url)">{{ t("banners.openOnGithub", { forge: notices.url.includes("gitlab") ? "GitLab" : github.words.forge }) }}</Button>
</template>
