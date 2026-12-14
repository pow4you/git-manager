<script setup lang="ts">
// Box: Shortcuts: every keyboard shortcut and what it does. They cannot be changed.
import { t } from "@/i18n";
import { SHORTCUT_IDS, shortcutLabel } from "@/shortcuts";
import SectionTitle from "../fields/SectionTitle.vue";
import SettingNote from "../fields/SettingNote.vue";
</script>

<template>
  <section>
    <SectionTitle>{{ t("settings.sections.shortcuts") }}</SectionTitle>
    <SettingNote>{{ t("settings.shortcuts.note") }}</SettingNote>
    <dl>
      <template v-for="id in SHORTCUT_IDS" :key="id">
        <dt><kbd>{{ shortcutLabel(id) }}</kbd></dt>
        <dd>{{ t(`settings.shortcuts.${id}`) }}</dd>
      </template>
    </dl>
  </section>
</template>

<style scoped>
dl {
  display: grid;
  grid-template-columns: max-content 1fr;
  gap: var(--s5) var(--s13);
  margin: var(--s13) 0 0;
}

dd {
  margin: 0;
}

kbd {
  display: inline-block;
  min-width: var(--h-pill);
  padding: 0 var(--s5);
  border: 0.0625rem solid var(--border);
  border-radius: var(--s5);
  background: var(--bg-subtle);
  font-family: var(--mono);
  font-size: var(--fs-sm);
  line-height: var(--h-line);
}
</style>
