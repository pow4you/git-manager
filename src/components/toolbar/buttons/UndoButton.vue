<script setup lang="ts">
// Element: after an operation that can be undone: puts the branches back.
import { Undo2Icon } from "lucide-vue-next";
import ToolbarButton from "../ToolbarButton.vue";
import { t } from "@/i18n";
import { useOperationsStore } from "@/stores/operations";
import { useRepoStore } from "@/stores/repo";

const operations = useOperationsStore();
const repo = useRepoStore();
</script>

<template>
  <ToolbarButton
    v-if="repo.op?.undo"
    :icon="Undo2Icon"
    :label="t('toolbar.undo')"
    collapse
    :disabled="operations.busy"
    :title="t('toolbar.undoTitle', { what: repo.op.undo })"
    @click="operations.undo"
  />
</template>
