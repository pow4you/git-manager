<script setup lang="ts">
// Box: the bottom of the sidebar: a GitHub problem, if any, Clean and Repository health.
import { BrushCleaningIcon, HeartPulseIcon } from "@lucide/vue";
import { t } from "@/i18n";
import { useDialogsStore } from "@/stores/dialogs";
import Button from "@/components/ui/Button.vue";
import ForgeError from "./ForgeError.vue";
import { useBranchesVM } from "@/viewmodels/branches";

const dialogs = useDialogsStore();
const branches = useBranchesVM();
</script>

<template>
  <div class="py-8 px-13 border-t border-border">
    <ForgeError />
    <div class="flex gap-5">
      <Button class="flex-1 min-w-0" :disabled="!branches.branchInfo" :title="t('sidebar.cleanupTitle')" @click="dialogs.open('cleanup')">
        <BrushCleaningIcon :size="14" aria-hidden="true" />{{ t("sidebar.cleanup") }}
      </Button>
      <Button
        icon
        class="aspect-auto w-34"
        :disabled="!branches.branchInfo"
        :title="`${t('menus.app.health')}\n${t('sidebar.healthTitle')}`"
        :aria-label="t('menus.app.health')"
        @click="dialogs.open('health')"
      >
        <HeartPulseIcon :size="14" aria-hidden="true" />
      </Button>
    </div>
  </div>
</template>
