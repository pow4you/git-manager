<script setup lang="ts">
// Element: switches to the Changes view.
import { t } from "@/i18n";
import { useUiStore } from "@/stores/ui";

const ui = useUiStore();
</script>

<template>
  <button class="primary" @click="ui.show('changes')">{{ t("history.workTreeDetail.openChanges") }}</button>
</template>
