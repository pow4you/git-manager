<script setup lang="ts">
// Element: opens New repository. `short` says "New" where the context says what is new.
import { PlusIcon } from "@lucide/vue";
import { t } from "@/i18n";
import { useDialogsStore } from "@/stores/dialogs";
import Button from "@/components/ui/Button.vue";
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
  <Button :title="t('toolbar.repo.newTitle')" @click="create">
    <PlusIcon :size="14" aria-hidden="true" />
    {{ short ? t("toolbar.repo.new") : t("toolbar.repo.newLong") }}
  </Button>
</template>
