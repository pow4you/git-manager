<script setup lang="ts">
// Box: a group of settings: its title, a line on what it is for when the title does not say it, a
// button beside them (slot `aside`), and its rows in one frame. `bare` leaves the frame out, for
// cards that have their own.
defineProps<{ title: string; hint?: string; bare?: boolean }>();
</script>

<template>
  <section class="mb-21">
    <div class="flex items-end justify-between gap-13 mb-8">
      <div class="flex flex-col gap-2 min-w-0">
        <h3 class="m-0 text-13">{{ title }}</h3>
        <p v-if="hint" class="m-0 text-muted">{{ hint }}</p>
      </div>
      <slot name="aside" />
    </div>
    <slot v-if="bare" />
    <div v-else class="@container/group flex flex-col px-13 border border-border rounded-8 divide-y divide-border"><slot /></div>
  </section>
</template>
