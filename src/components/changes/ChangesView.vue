<script setup lang="ts">
// Box: the Changes view: the changed files and the commit form on the left, and on the right the
// selected file's diff, where lines and blocks can be staged (or a note while there is nothing to
// commit). Files : diff = 1 : φ.
import { t } from "@/i18n";
import DiffView from "@/components/diff/DiffView.vue";
import ChangesSide from "./side/ChangesSide.vue";
import { useChangesVM } from "@/viewmodels/changes";

const changes = useChangesVM();
</script>

<template>
  <div class="changes grid grid-cols-[minmax(15rem,38.2%)_minmax(0,1fr)] min-h-0 min-w-0">
    <ChangesSide />
    <DiffView v-if="changes.selectedFile" :file="changes.selectedFile" />
    <div v-else class="grid place-items-center p-21 text-muted">{{ t("changes.nothing") }}</div>
  </div>
</template>
