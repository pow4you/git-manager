<script setup lang="ts">
// Element: which placeholders a custom command gets, and what is left out when only the
// repository is opened.
</script>

<template>
  <i18n-t keypath="settings.ide.commandHint" tag="p" class="hint muted">
    <template #repo><span class="mono">{repo}</span></template>
    <template #file><span class="mono">{file}</span></template>
    <template #line><span class="mono">{line}</span></template>
  </i18n-t>
</template>

<style scoped>
.hint {
  font-size: var(--fs-sm);
}
</style>
