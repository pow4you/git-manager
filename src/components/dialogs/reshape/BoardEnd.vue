<script setup lang="ts">
// Box: the row under the last commit of the board: the commit they build on, which stays as it is,
// with Show earlier commits, or why it goes no further.
import { shortSha } from "@/format";
import { t } from "@/i18n";
import Button from "@/components/ui/Button.vue";
import { useReshape } from "./reshape";

const r = useReshape();
</script>

<template>
  <li v-if="r.plan" class="flex items-center gap-8 min-w-0 py-5 px-8 border-0 border-dashed border-border [&:not(:first-child)]:border-t text-12 text-muted">
    <span class="font-mono">{{ shortSha(r.plan.base) }}</span>
    <span class="flex-1 min-w-0 truncate" :title="r.plan.baseSubject">{{ r.plan.baseSubject }}</span>
    <span v-if="r.plan.stops">{{ t(`dialogs.reshape.stopsAt.${r.plan.stops}`) }}</span>
    <Button v-else variant="link" type="button" :disabled="r.busy || r.fetching" @click="r.showEarlier">{{ t("dialogs.reshape.earlier") }}</Button>
  </li>
</template>
