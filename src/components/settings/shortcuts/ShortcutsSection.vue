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
    <dl class="grid grid-cols-[max-content_1fr] gap-y-5 gap-x-13 mt-13 mx-0 mb-0">
      <template v-for="id in SHORTCUT_IDS" :key="id">
        <dt>
          <kbd
            class="inline-block min-w-pill py-0 px-5 border border-border rounded-(--s5) bg-bg-subtle font-mono text-12 leading-line"
            >{{ shortcutLabel(id) }}</kbd
          >
        </dt>
        <dd class="m-0">{{ t(`settings.shortcuts.${id}`) }}</dd>
      </template>
    </dl>
  </section>
</template>
