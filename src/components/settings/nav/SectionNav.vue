<script setup lang="ts">
// Box: the list of Settings sections.
import SectionTab from "./SectionTab.vue";
</script>

<template>
  <nav class="sections">
    <SectionTab section="general" />
    <SectionTab section="branches" />
    <SectionTab section="ide" />
    <SectionTab section="accounts" />
    <SectionTab section="shortcuts" />
    <SectionTab section="about" />
  </nav>
</template>

<style scoped>
.sections {
  display: flex;
  flex-direction: column;
  gap: var(--s2);
  padding: var(--s13) var(--s8);
  border-right: 0.0625rem solid var(--border);
}
</style>
