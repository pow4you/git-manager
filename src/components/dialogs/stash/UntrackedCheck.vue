<script setup lang="ts">
// Element: whether new files go into the stash too. Only when there are any.
import { t } from "@/i18n";
import DialogCheck from "../shared/DialogCheck.vue";
import { useStash } from "./stash";

const stash = useStash();
</script>

<template>
  <DialogCheck v-model="stash.untracked" :disabled="stash.busy || !stash.hasUntracked">{{ t("dialogs.stash.untracked") }}</DialogCheck>
</template>
