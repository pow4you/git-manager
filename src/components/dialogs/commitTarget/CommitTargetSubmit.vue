<script setup lang="ts">
// Element: moves or copies the commit to the chosen branch.
import { t } from "@/i18n";
import { useCommitTarget } from "./commitTarget";

const c = useCommitTarget();
</script>

<template>
  <button class="primary" :disabled="c.busy || c.checking || !c.target || c.conflicts?.refuses" @click="c.submit">
    {{
      c.busy
        ? t("common.working")
        : t(c.mode === "move" ? "dialogs.commitTarget.moveTo" : "dialogs.commitTarget.copyTo", { target: c.target })
    }}
  </button>
</template>
