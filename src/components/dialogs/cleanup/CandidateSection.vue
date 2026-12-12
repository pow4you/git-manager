<script setup lang="ts">
// Box: one kind of branches (local or remote), with All and None.
import type { Candidate } from "@/api";
import { t } from "@/i18n";
import BranchList from "./BranchList.vue";
import CandidateRow from "./CandidateRow.vue";
import { targetKey, useCleanup } from "./cleanup";
import ListHead from "./ListHead.vue";

defineProps<{ title: string; list: Candidate[] }>();
const c = useCleanup();
</script>

<template>
  <section>
    <ListHead :title="title">
      <button class="link" @click="c.setAll(list, true)">{{ t("dialogs.cleanup.all") }}</button>
      <button class="link" @click="c.setAll(list, false)">{{ t("dialogs.cleanup.none") }}</button>
    </ListHead>
    <BranchList>
      <CandidateRow v-for="x in list" :key="targetKey(x.target)" :candidate="x" />
    </BranchList>
  </section>
</template>
