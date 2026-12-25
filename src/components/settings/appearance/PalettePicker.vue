<script setup lang="ts">
// Box: the palettes as cards, each with a small preview in its own colours. Radio buttons.
import { t } from "@/i18n";
import Button from "@/components/ui/Button.vue";
import { PALETTES } from "@/theme";
import { useAppVM } from "@/viewmodels/app";

const app = useAppVM();
</script>

<template>
  <span class="flex flex-wrap gap-8" role="radiogroup" :aria-label="t('settings.appearance.palette')">
    <!-- Each preview carries its own data-palette, so it shows that palette's colours. -->
    <Button
      v-for="p in PALETTES"
      :key="p"
      variant="quiet"
      role="radio"
      :aria-checked="app.values.palette === p"
      class="flex-col items-start gap-5 h-auto p-5 border-border aria-checked:border-accent aria-checked:shadow-[0_0_0_0.0625rem_var(--accent)]"
      @click="app.form.update({ palette: p })"
    >
      <span :data-palette="p" class="flex w-[5.5625rem] h-34 overflow-hidden rounded-8 border border-border bg-bg" aria-hidden="true">
        <span class="w-21 bg-surface-sidebar border-r border-(--sidebar-border)" />
        <span class="flex flex-col flex-auto min-w-0">
          <span class="h-8 bg-surface-toolbar border-b border-(--toolbar-border)" />
          <span class="flex flex-auto items-center gap-3 px-5">
            <span class="size-5 rounded-full bg-accent" />
            <span class="h-3 flex-auto rounded-full bg-muted" />
          </span>
        </span>
      </span>
      {{ t(`settings.appearance.palettes.${p}`) }}
    </Button>
  </span>
</template>
