<script setup lang="ts">
// Element: the text size in percent. Typed sizes count on Enter or when the field loses focus, so the
// text does not jump while typing; the arrows count at once. Slots as in SwitchRow.
import { t } from "@/i18n";
import { TEXT_SIZE, textSizeFrom } from "@/display";

const size = defineModel<number>({ required: true });

function take(e: Event) {
  const field = e.target as HTMLInputElement;
  const typed = textSizeFrom(field.value) ?? size.value;
  if (typed !== size.value) size.value = typed;
  // What was typed may not be what can be set.
  field.value = String(typed);
}
</script>

<template>
  <div class="flex items-center justify-between gap-21 py-8">
    <label for="text-size" class="flex flex-col gap-2">
      <span class="flex flex-wrap items-center gap-x-8 font-medium">{{ t("settings.accessibility.textSize") }}<slot name="badge" /></span>
      <span class="text-muted">{{ t("settings.accessibility.textSizeHint", { least: TEXT_SIZE.least, most: TEXT_SIZE.most }) }}</span>
    </label>
    <span class="flex flex-none items-center gap-8">
      <slot />
      <input
        id="text-size"
        type="number"
        class="w-[4.5rem] py-5 px-8 select-text text-right text-inherit text-13 bg-bg border border-border rounded-8"
        :min="TEXT_SIZE.least"
        :max="TEXT_SIZE.most"
        :step="TEXT_SIZE.step"
        :value="size"
        @change="take"
      />
      <span aria-hidden="true">%</span>
    </span>
  </div>
</template>
