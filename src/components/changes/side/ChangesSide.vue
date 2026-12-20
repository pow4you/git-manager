<script setup lang="ts">
// Box: the left column of Changes: the file list with its head, and the commit form.
import { t } from "@/i18n";
import CommitForm from "../commit/CommitForm.vue";
import ChangesFiles from "./ChangesFiles.vue";
import ChangesListHead from "./ChangesListHead.vue";
import { useSyncVM } from "@/viewmodels/sync";


const sync = useSyncVM();
</script>

<template>
  <div class="flex flex-col min-h-0 border-r border-border">
    <ChangesListHead />
    <ChangesFiles class="flex-1 min-h-0" />
    <div v-if="!sync.files.length" class="flex-1 p-13 text-muted">{{ t("changes.clean") }}</div>
    <CommitForm />
  </div>
</template>
