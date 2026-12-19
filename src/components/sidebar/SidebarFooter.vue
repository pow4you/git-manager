<script setup lang="ts">
// Box: the bottom of the sidebar: a GitHub problem, if any, and Clean up branches.
import { BrushCleaningIcon } from "@lucide/vue";
import { t } from "@/i18n";
import { useDialogsStore } from "@/stores/dialogs";
import { useRepoStore } from "@/stores/repo";
import Button from "@/components/ui/Button.vue";
import ForgeError from "./ForgeError.vue";

const dialogs = useDialogsStore();
const repo = useRepoStore();
</script>

<template>
  <div class="py-8 px-13 border-t border-border">
    <ForgeError />
    <Button class="w-full" :disabled="!repo.branchInfo" @click="dialogs.open('cleanup')"><BrushCleaningIcon :size="14" aria-hidden="true" />{{ t("sidebar.cleanup") }}</Button>
  </div>
</template>
