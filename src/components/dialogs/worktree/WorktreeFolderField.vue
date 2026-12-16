<script setup lang="ts">
// Box: the new worktree's folder; next to the repository as `<repo>-<branch>` until edited.
import { computed } from "vue";
import { t } from "@/i18n";
import FolderField from "../shared/FolderField.vue";
import { useWorktree } from "./worktree";

const wt = useWorktree();
const folder = computed({ get: () => wt.folder, set: (v: string) => wt.editFolder(v) });
</script>

<template>
  <FolderField v-model="folder" :label="t('dialogs.worktree.folder')" :disabled="wt.busy" />
</template>
