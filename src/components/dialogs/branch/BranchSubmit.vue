<script setup lang="ts">
// Element: renames, or creates (and switches to) the branch.
import { t } from "@/i18n";
import { useBranch } from "./branch";

const b = useBranch();
</script>

<template>
  <button class="primary" type="submit" form="branch-form" :disabled="!b.canSubmit">
    {{
      b.mode === "rename"
        ? t("dialogs.branch.rename")
        : b.switchTo
          ? t("dialogs.branch.createAndSwitch")
          : t("dialogs.branch.create")
    }}
  </button>
</template>
