<script setup lang="ts">
// Box: the Git log view: its header with the filters, then the commands, newest first. Read again
// every few seconds while it is open.
import { onBeforeUnmount, onMounted } from "vue";
import { t } from "@/i18n";
import { callKey, useGitLogStore } from "@/stores/gitLog";
import GitLogHeader from "./GitLogHeader.vue";
import GitLogRow from "./GitLogRow.vue";

const log = useGitLogStore();
let timer: ReturnType<typeof setInterval> | undefined;
onMounted(() => {
  void log.load();
  timer = setInterval(() => void log.load(), 3_000);
});
onBeforeUnmount(() => clearInterval(timer));
</script>

<template>
  <div class="git-log">
    <GitLogHeader />
    <ol class="scroll">
      <GitLogRow v-for="c in log.shown" :key="callKey(c)" :call="c" />
      <li v-if="!log.shown.length" class="empty muted">{{ t("gitLog.empty") }}</li>
    </ol>
  </div>
</template>

<style scoped>
.git-log {
  display: flex;
  flex-direction: column;
  min-height: 0;
  min-width: 0;
}

.scroll {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  margin: 0;
  padding: var(--s5) 0 var(--s21);
  list-style: none;
}

.empty {
  padding: var(--s21);
}
</style>
