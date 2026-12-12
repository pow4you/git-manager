<script setup lang="ts">
// Element: at the foot of the branch list: opens New branch.
import { t } from "@/i18n";
import { useOperationsStore } from "@/stores/operations";
import { useDropdown } from "@/components/ui/dropdown";

const operations = useOperationsStore();
const dropdown = useDropdown();

function create() {
  dropdown?.close();
  operations.newBranch();
}
</script>

<template>
  <button :title="t('toolbar.branch.newTitle')" @click="create">{{ t("toolbar.branch.new") }}</button>
</template>
