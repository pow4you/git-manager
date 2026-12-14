<script setup lang="ts">
// Box: how much more history: a year further back, 1,000 more commits, or all of it.
import { t } from "@/i18n";
import ChoiceLabel from "../shared/ChoiceLabel.vue";
import { useCompleteClone } from "./completeClone";

const c = useCompleteClone();
</script>

<template>
  <div class="choices">
    <ChoiceLabel v-if="c.yearDate">
      <input v-model="c.more" type="radio" name="more" value="year" :disabled="c.busy" />{{ t("dialogs.completeClone.history.year", { date: c.yearDate }) }}
    </ChoiceLabel>
    <ChoiceLabel><input v-model="c.more" type="radio" name="more" value="commits" :disabled="c.busy" />{{ t("dialogs.completeClone.history.commits") }}</ChoiceLabel>
    <ChoiceLabel><input v-model="c.more" type="radio" name="more" value="all" :disabled="c.busy" />{{ t("dialogs.completeClone.history.all") }}</ChoiceLabel>
  </div>
</template>

<style scoped>
.choices {
  display: flex;
  flex-direction: column;
  gap: var(--s5);
  margin-bottom: var(--s8);
}
</style>
