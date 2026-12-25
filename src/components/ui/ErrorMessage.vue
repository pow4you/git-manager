<script setup lang="ts">
// Element: an error in short: what is wrong, what to do, whether everything was put back, and
// Details to unfold for what git or the server printed (it scrolls when long).
import { computed } from "vue";
import { t } from "@/i18n";
import { explain } from "@/problems";

const props = defineProps<{ error: string; note?: string | null }>();
const problem = computed(() => explain(props.error));
const note = computed(() => props.note ?? (problem.value.putBack ? t("problems.putBack") : null));
</script>

<template>
  <div class="flex flex-col gap-2 min-w-0 select-text [overflow-wrap:anywhere]">
    <span>
      <span class="text-danger" :class="problem.todo && 'font-semibold'">{{ problem.title }}</span>
      <template v-if="problem.todo">{{ " " }}<span class="text-fg">{{ problem.todo }}</span></template>
      <template v-if="note">{{ " " }}<span class="text-muted">{{ note }}</span></template>
    </span>
    <details v-if="problem.details" :key="error">
      <summary class="w-fit text-12 text-muted cursor-pointer">{{ t("problems.details") }}</summary>
      <pre class="max-h-[12rem] overflow-auto mt-5 mx-0 mb-0 p-8 font-mono text-12 whitespace-pre-wrap text-muted bg-bg-subtle border border-border rounded-8">{{ problem.details }}</pre>
    </details>
  </div>
</template>
