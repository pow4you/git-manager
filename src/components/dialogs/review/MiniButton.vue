<script setup lang="ts">
// Element: a small text button on the board; its text comes in the slot.
import Button from "@/components/ui/Button.vue";
</script>

<template>
  <Button class="py-0 px-5 text-10"><slot /></Button>
</template>
