<script setup lang="ts">
// Box: title, what an operation in progress (rebase, merge...) needs if any, the size of the
// changes, and Open Changes.
import { FileDiffIcon } from "@lucide/vue";
import { t } from "@/i18n";
import { useUiStore } from "@/stores/ui";
import Button from "@/components/ui/Button.vue";
import WorkTreeSummary from "./WorkTreeSummary.vue";
import { useRewriteVM } from "@/viewmodels/rewrite";


const rewrite = useRewriteVM();
const ui = useUiStore();
</script>

<template>
  <header class="pt-13 px-13 pb-8 border-b border-border">
    <h2 class="mt-0 mx-0 mb-5 text-16 font-semibold">{{ t("history.workTreeDetail.title") }}</h2>
    <p v-if="rewrite.message" class="mt-0 mx-0 mb-8 py-5 px-8 rounded-8 bg-bg-subtle">{{ rewrite.message }}</p>
    <WorkTreeSummary class="mt-0 mx-0 mb-8" />
    <Button variant="primary" @click="ui.jump('changes')"><FileDiffIcon :size="14" aria-hidden="true" />{{ t("history.workTreeDetail.openChanges") }}</Button>
  </header>
</template>
