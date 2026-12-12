<script setup lang="ts">
// Element: opens New repository. `short` says "New..." where the context says what is new.
import { t } from "@/i18n";
import { useDialogsStore } from "@/stores/dialogs";
import { useDropdown } from "@/components/ui/dropdown";

defineProps<{ short?: boolean }>();
const dialogs = useDialogsStore();
const dropdown = useDropdown();

function create() {
  dropdown?.close();
  dialogs.open("newRepo");
}
</script>

<template>
  <button :title="t('toolbar.repo.newTitle')" @click="create">
    {{ short ? t("toolbar.repo.new") : t("toolbar.repo.newLong") }}
  </button>
</template>
