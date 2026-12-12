<script setup lang="ts">
// Element: the follow-up a notice offers, such as restoring stashed changes.
import { useNoticesStore } from "@/stores/notices";

const notices = useNoticesStore();
</script>

<template>
  <button v-if="notices.action && notices.action.for === notices.notice" class="link" @click="notices.action.run()">
    {{ notices.action.label }}
  </button>
</template>
