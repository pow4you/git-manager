<script setup lang="ts">
// Box: the bars under the toolbar: an error, a notice, commits on a protected branch, and an
// operation in progress.
import ErrorBanner from "./ErrorBanner.vue";
import NoticeBanner from "./NoticeBanner.vue";
import OperationBanner from "./OperationBanner.vue";
import StrayBanner from "./StrayBanner.vue";
</script>

<template>
  <ErrorBanner />
  <NoticeBanner />
  <StrayBanner />
  <OperationBanner />
</template>
