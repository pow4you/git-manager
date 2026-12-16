<script setup lang="ts">
// Element: the button that sends the files; says so when it replaces some.
import { t } from "@/i18n";

defineProps<{ disabled: boolean; replaces: boolean }>();
</script>

<template>
  <button class="primary" :disabled="disabled">
    {{ replaces ? t("dialogs.attachFiles.attachReplace") : t("dialogs.attachFiles.attach") }}
  </button>
</template>
