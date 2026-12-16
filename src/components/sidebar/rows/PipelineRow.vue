<script setup lang="ts">
// Box: one pipeline run: its state (a turning ring while it runs), name and number, branch, and
// how long it took or has been running. Click shows its commit in History, double-click opens it
// on the forge, right-click opens its menu (Run failed jobs again).
import { computed } from "vue";
import type { Pipeline } from "@/api";
import { relativeTime } from "@/api";
import { isoSecs, runDuration, shortDuration } from "@/forgeTime";
import { t } from "@/i18n";
import { openPipelineMenu } from "@/menus";
import { useGithubStore } from "@/stores/github";
import { useHistoryStore } from "@/stores/history";
import { useNoticesStore } from "@/stores/notices";
import { useRepoStore } from "@/stores/repo";
import RowName from "@/components/ui/RowName.vue";
import StatusDot from "@/components/ui/StatusDot.vue";
import SidebarRow from "./SidebarRow.vue";

const props = defineProps<{ run: Pipeline }>();
const github = useGithubStore();
const history = useHistoryStore();
const repo = useRepoStore();
const notices = useNoticesStore();

const running = computed(() => props.run.state === "running" || props.run.state === "queued");
const duration = computed(() => {
  const d = runDuration(props.run.startedAt, props.run.updatedAt, running.value);
  return d === null ? "" : shortDuration(d);
});
const title = computed(() => {
  const p = props.run;
  const started = isoSecs(p.startedAt);
  const lines = [
    t("forge.pipeline.title", {
      name: p.name,
      number: p.number,
      branch: p.branch,
      state: t(`forge.pipeline.${p.state}`),
      when: started === null ? "" : relativeTime(started),
    }),
  ];
  if (duration.value) lines.push(t(running.value ? "forge.pipeline.runningFor" : "forge.pipeline.took", { duration: duration.value }));
  lines.push(t("forge.pipeline.openHint", { ...github.words }));
  return lines.join("\n");
});

function show() {
  const sha = props.run.sha;
  if (repo.graph?.rows.some((r) => r.hash === sha)) history.selectAndReveal(sha);
  else notices.fail(t("history.olderThanLoaded", { branch: sha.slice(0, 7) }));
}
</script>

<template>
  <SidebarRow
    class="pipeline"
    flat
    :title="title"
    @click="show"
    @dblclick="github.open(run.url)"
    @contextmenu.prevent.stop="openPipelineMenu(run, $event.clientX, $event.clientY)"
  >
    <StatusDot :state="run.state" />
    <RowName>{{ run.name }}</RowName>
    <span class="shrink grow-0 max-w-[40%] truncate text-10 text-muted">{{ run.branch }}</span>
    <span class="shrink-0 text-10 text-muted tabular-nums">{{ duration }}</span>
  </SidebarRow>
</template>
