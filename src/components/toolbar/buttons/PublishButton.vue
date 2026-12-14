<script setup lang="ts">
// Element: while the repository has no GitHub remote: opens Publish to GitHub.
import { CloudUploadIcon } from "lucide-vue-next";
import ToolbarButton from "../ToolbarButton.vue";
import { t } from "@/i18n";
import { useDialogsStore } from "@/stores/dialogs";
import { useGithubStore } from "@/stores/github";
import { useOperationsStore } from "@/stores/operations";
import { useRepoStore } from "@/stores/repo";

const dialogs = useDialogsStore();
const github = useGithubStore();
const operations = useOperationsStore();
const repo = useRepoStore();
</script>

<template>
  <ToolbarButton
    v-if="repo.headBranch && github.canPublish"
    :icon="CloudUploadIcon"
    :label="t('toolbar.publish')"
    :disabled="operations.busy || repo.opBlocked"
    :title="t('toolbar.publishTitle')"
    @click="dialogs.open('publish')"
  />
</template>
