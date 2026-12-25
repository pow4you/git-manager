<script setup lang="ts">
// Element: writes a message from the staged changes into the fields that are free.
import { WandSparklesIcon } from "@lucide/vue";
import { computed } from "vue";
import { t } from "@/i18n";
import Button from "@/components/ui/Button.vue";
import { useChangesVM } from "@/viewmodels/changes";

const changes = useChangesVM();

const blocked = computed(() => changes.stagedCount === 0 || (!changes.summaryFree && !changes.descriptionFree));
const title = computed(() => {
  if (changes.stagedCount === 0) return t("changes.suggestNothingStaged");
  if (!changes.summaryFree && !changes.descriptionFree) return t("changes.suggestNotFree");
  return t("changes.suggestTitle");
});
const text = computed(() => t(changes.suggesting ? "changes.suggesting" : "changes.suggest"));
</script>

<template>
  <Button
    type="button"
    class="suggest"
    :disabled="changes.busy || changes.suggesting || blocked"
    :title="title"
    :aria-label="text"
    @click="changes.suggest"
  >
    <WandSparklesIcon class="flex-none" :size="14" aria-hidden="true" />
    <span class="@max-[26em]/commit:hidden">{{ text }}</span>
  </Button>
</template>
