<script setup lang="ts">
// Element: "Dismiss" as a link button. Clicks fall through to the caller.
import { t } from "@/i18n";
</script>

<template>
  <button class="link">{{ t("banners.dismiss") }}</button>
</template>
