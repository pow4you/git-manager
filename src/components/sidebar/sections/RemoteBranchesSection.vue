<script setup lang="ts">
// Box: the Remote section: each remote's branches under its name. The filter matches the full
// name, so `origin/x` finds them.
import { t } from "@/i18n";
import { useSidebarStore } from "@/stores/sidebar";
import EmptyNote from "../list/EmptyNote.vue";
import RemoteSection from "../list/RemoteSection.vue";
import SidebarSection from "./SidebarSection.vue";

const sidebar = useSidebarStore();
</script>

<template>
  <SidebarSection id="remote" :title="t('sidebar.sections.remote')" :count="sidebar.remote.length">
    <RemoteSection v-for="sec in sidebar.remoteSections" :key="sec.remote" :section="sec" />
    <EmptyNote v-if="sidebar.remote.length === 0">
      {{ sidebar.filtering ? t("sidebar.empty.noMatches") : t("sidebar.empty.remote") }}
    </EmptyNote>
  </SidebarSection>
</template>
