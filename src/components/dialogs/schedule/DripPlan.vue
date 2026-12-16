<script setup lang="ts">
// Element: each unpushed commit with the time it is pushed.
import { t } from "@/i18n";
import { formatWhen } from "@/when";
import { useSchedule } from "./schedule";

const s = useSchedule();
</script>

<template>
  <div class="plan">
    <table>
      <thead>
        <tr>
          <th>#</th>
          <th>{{ t("dialogs.schedule.commit") }}</th>
          <th>{{ t("dialogs.schedule.pushAt") }}</th>
        </tr>
      </thead>
      <tbody>
        <tr v-for="(c, i) in s.source?.commits ?? []" :key="c.hash">
          <td class="muted">{{ i + 1 }}</td>
          <td class="subject"><span class="mono muted">{{ c.hash.slice(0, 7) }}</span> {{ c.subject }}</td>
          <td class="when">{{ s.dues[i] ? formatWhen(s.dues[i]) : "" }}</td>
        </tr>
      </tbody>
    </table>
  </div>
</template>

<style scoped>
.plan {
  min-height: 0;
  overflow: auto;
  max-height: 17.5rem;
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
}

table {
  width: 100%;
  border-collapse: collapse;
  font-size: var(--fs-sm);
}

th {
  position: sticky;
  top: 0;
  text-align: left;
  font-weight: 600;
  background: var(--bg-subtle);
}

th,
td {
  padding: var(--s5) var(--s8);
  border-bottom: 0.0625rem solid var(--border);
}

.subject {
  max-width: 20rem;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.when {
  white-space: nowrap;
}
</style>
