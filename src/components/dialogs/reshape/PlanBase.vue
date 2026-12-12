<script setup lang="ts">
// Element: the commit the branch builds on, and how the list works.
import { useReshape } from "./reshape";

const r = useReshape();
</script>

<template>
  <i18n-t v-if="r.plan" keypath="dialogs.reshape.onTop" tag="p" class="muted">
    <template #base><span class="mono">{{ r.plan.base.slice(0, 8) }}</span></template>
    <template #subject>{{ r.plan.baseSubject }}</template>
  </i18n-t>
</template>
