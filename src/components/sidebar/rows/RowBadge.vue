<script setup lang="ts">
// Element: a small rounded label at the end of a sidebar row ("2 changes", "local", "missing");
// `tone` picks one of the app's badge colours, `title` explains it.
const props = withDefaults(defineProps<{ tone?: "muted" | "tag" | "local" | "remote" | "warn"; title?: string }>(), {
  tone: "muted",
  title: undefined,
});

const TONES = {
  muted: "bg-bg-hover text-muted",
  tag: "bg-badge-tag text-badge-tag-text",
  local: "bg-badge-local text-badge-local-text",
  remote: "bg-badge-remote text-badge-remote-text",
  // Something to look at: a missing folder, a tag that differs, a remote that could not be reached.
  warn: "bg-diff-del text-fg",
};
</script>

<template>
  <span class="badge inline-flex shrink-0 items-center px-5 rounded-full text-10 leading-pill whitespace-nowrap align-middle" :class="TONES[props.tone]" :title="title"
    ><slot
  /></span>
</template>
