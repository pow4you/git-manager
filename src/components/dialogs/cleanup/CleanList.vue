<script setup lang="ts">
// Box: what happened, as a bordered list; its rows (<li>) come in the slot and get the row look here:
// a line between them, a hover. A default only (:where), so a row's own classes win.
const ROWS =
  "[:where(&)>li]:flex [:where(&)>li]:items-center [:where(&)>li]:gap-8 [:where(&)>li]:py-5 [:where(&)>li]:px-8 [:where(&)>li]:cursor-default [:where(&)>li+li]:border-t [:where(&)>li+li]:border-border [:where(&)>li:hover]:bg-bg-hover";
</script>

<template>
  <ul class="list-none m-0 p-0 border border-border rounded-8" :class="ROWS"><slot /></ul>
</template>
