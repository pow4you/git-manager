<script setup lang="ts">
// Box: the Remote section: each remote's branches under its name. The filter matches the full
// name, so `origin/x` finds them.
import { computed } from "vue";
import { t } from "@/i18n";
import { useSidebarStore } from "@/stores/sidebar";
import EmptyNote from "../list/EmptyNote.vue";
import RemoteSection from "../list/RemoteSection.vue";
import SidebarSection from "./SidebarSection.vue";

const sidebar = useSidebarStore();
/** Each remote has a heading over its rows. */
const rows = computed(() => sidebar.remoteSections.reduce((n, s) => n + s.rows.length + 1, 0));
</script>

<template>
  <SidebarSection id="remote" :title="t('sidebar.sections.remote')" :count="sidebar.remote.length" :rows="rows">
    <RemoteSection v-for="sec in sidebar.remoteSections" :key="sec.remote" :section="sec" />
    <EmptyNote v-if="sidebar.remote.length === 0">
      {{ sidebar.filtering ? t("sidebar.empty.noMatches") : t("sidebar.empty.remote") }}
    </EmptyNote>
  </SidebarSection>
</template>
