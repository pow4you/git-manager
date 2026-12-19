<script setup lang="ts">
// Box: the bars under the toolbar: an error, a notice, commits on a protected branch, commits on
// a detached HEAD, and an operation in progress.
import DetachedBanner from "./DetachedBanner.vue";
import ErrorBanner from "./ErrorBanner.vue";
import NoticeBanner from "./NoticeBanner.vue";
import OperationBanner from "./OperationBanner.vue";
import StrayBanner from "./StrayBanner.vue";
</script>

<template>
  <ErrorBanner />
  <NoticeBanner />
  <StrayBanner />
  <DetachedBanner />
  <OperationBanner />
</template>
