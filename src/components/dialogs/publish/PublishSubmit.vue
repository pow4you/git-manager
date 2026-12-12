<script setup lang="ts">
// Element: Continue to the confirmation, then Create the repository.
import { t } from "@/i18n";
import { usePublish } from "./publish";

const p = usePublish();
</script>

<template>
  <button class="primary" type="submit" form="publish-form" :disabled="!p.ready || p.busy">
    {{
      p.busy
        ? t("dialogs.publish.publishing")
        : p.confirming
          ? t(p.isPrivate ? "dialogs.publish.createPrivate" : "dialogs.publish.createPublic")
          : t("dialogs.publish.continue")
    }}
  </button>
</template>
