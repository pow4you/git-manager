<script setup lang="ts">
// Box: the branches of one remote, as a tree of folders, under the remote's name; right-click on
// the name opens the remote's menu.
import { openRemoteMenu } from "@/menus";
import type { RemoteSectionData } from "@/stores/sidebar";
import FolderRow from "../rows/FolderRow.vue";
import RemoteBranchRow from "../rows/RemoteBranchRow.vue";
import SectionHeader from "./SectionHeader.vue";

defineProps<{ section: RemoteSectionData }>();
</script>

<template>
  <SectionHeader :title="section.remote" @contextmenu.prevent.stop="openRemoteMenu(section.remote, $event.clientX, $event.clientY)" />
  <template v-for="row in section.rows" :key="row.key">
    <FolderRow v-if="row.kind === 'folder'" :row="row" :remote="section.remote" />
    <RemoteBranchRow v-else :row="row" :nested="section.nested" />
  </template>
</template>
