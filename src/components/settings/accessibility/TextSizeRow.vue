<script setup lang="ts">
// Element: the text size in percent, and Reset. Typed sizes count on Enter or when the field loses
// focus, so the text does not jump while typing; the arrows count at once.
import { RotateCcwIcon } from "@lucide/vue";
import { t } from "@/i18n";
import Button from "@/components/ui/Button.vue";
import { TEXT_SIZE, textSizeFrom } from "@/display";

const size = defineModel<number>({ required: true });

function take(e: Event) {
  const field = e.target as HTMLInputElement;
  size.value = textSizeFrom(field.value) ?? size.value;
  // What was typed may not be what can be set.
  field.value = String(size.value);
}
</script>

<template>
  <div class="flex items-center justify-between gap-21 py-8">
    <label for="text-size" class="flex flex-col gap-2">
      <span class="font-medium">{{ t("settings.accessibility.textSize") }}</span>
      <span class="text-muted">{{ t("settings.accessibility.textSizeHint", { least: TEXT_SIZE.least, most: TEXT_SIZE.most }) }}</span>
    </label>
    <span class="flex flex-none items-center gap-8">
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
      <Button :disabled="size === TEXT_SIZE.usual" :title="t('settings.accessibility.resetTitle', { usual: TEXT_SIZE.usual })" @click="size = TEXT_SIZE.usual">
        <RotateCcwIcon :size="14" aria-hidden="true" />{{ t("settings.accessibility.reset") }}
      </Button>
    </span>
  </div>
</template>
