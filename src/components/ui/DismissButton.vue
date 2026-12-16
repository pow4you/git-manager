<script setup lang="ts">
// Element: "Dismiss" as a link button. Clicks fall through to the caller.
import { t } from "@/i18n";
import Button from "./Button.vue";
</script>

<template>
  <Button variant="link">{{ t("banners.dismiss") }}</Button>
</template>
