<script setup lang="ts">
// Box: the unpushed commits, oldest first, with the column heads.
import { t } from "@/i18n";
import RedateRow from "./RedateRow.vue";
import { useRedate } from "./redate";

const r = useRedate();
</script>

<template>
  <div class="table">
    <table>
      <thead>
        <tr>
          <th :title="t('dialogs.redate.fromTitle')">{{ t("dialogs.redate.from") }}</th>
          <th>{{ t("dialogs.redate.commit") }}</th>
          <th>{{ t("dialogs.redate.dateNow") }}</th>
          <th>{{ t("dialogs.redate.newDate") }}</th>
        </tr>
      </thead>
      <tbody>
        <RedateRow v-for="(c, i) in r.source?.commits ?? []" :key="c.hash" :commit="c" :index="i" />
      </tbody>
    </table>
  </div>
</template>

<style scoped>
.table {
  flex: 1;
  min-height: 0;
  overflow: auto;
  margin: 0 1.25rem;
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
}

table {
  width: 100%;
  border-collapse: collapse;
  font-size: 0.75rem;
}

th {
  position: sticky;
  top: 0;
  text-align: left;
  font-weight: 600;
  background: var(--bg-subtle);
  padding: 0.25rem 0.5rem;
  border-bottom: 0.0625rem solid var(--border);
}
</style>
