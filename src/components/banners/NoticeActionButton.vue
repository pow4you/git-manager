<script setup lang="ts">
// Element: the follow-up a notice offers, such as restoring stashed changes.
import { useNoticesStore } from "@/stores/notices";
import Button from "@/components/ui/Button.vue";

const notices = useNoticesStore();
</script>

<template>
  <Button v-if="notices.action && notices.action.for === notices.notice" variant="link" @click="notices.action.run()">
    {{ notices.action.label }}
  </Button>
</template>
