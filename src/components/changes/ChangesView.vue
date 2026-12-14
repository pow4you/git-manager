<script setup lang="ts">
// Box: the Changes view: the changed files and the commit form on the left, the selected file's
// diff on the right.
import ChangesDiff from "./ChangesDiff.vue";
import ChangesSide from "./side/ChangesSide.vue";
</script>

<template>
  <div class="changes">
    <ChangesSide />
    <ChangesDiff />
  </div>
</template>

<style scoped>
.changes {
  display: grid;
  /* files : diff = 1 : φ */
  grid-template-columns: minmax(15rem, 38.2%) minmax(0, 1fr);
  min-height: 0;
  min-width: 0;
}
</style>
