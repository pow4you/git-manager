<script setup lang="ts">
// Element: writes a message from the staged changes into the fields that are free.
import { WandSparklesIcon } from "lucide-vue-next";
import { computed } from "vue";
import { t } from "@/i18n";
import { useChangesStore } from "@/stores/changes";
import Button from "@/components/ui/Button.vue";

const changes = useChangesStore();

const blocked = computed(() => changes.stagedCount === 0 || (!changes.summaryFree && !changes.descriptionFree));
const title = computed(() => {
  if (changes.stagedCount === 0) return t("changes.suggestNothingStaged");
  if (!changes.summaryFree && !changes.descriptionFree) return t("changes.suggestNotFree");
  return t("changes.suggestTitle");
});
</script>

<template>
  <Button
    type="button"
    class="suggest"
    :disabled="changes.busy || changes.suggesting || blocked"
    :title="title"
    @click="changes.suggest"
  >
    <WandSparklesIcon :size="14" /> {{ changes.suggesting ? t("changes.suggesting") : t("changes.suggest") }}
  </Button>
</template>
