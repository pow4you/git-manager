<script setup lang="ts">
// Box: one file of a release, under it: its type icon, name and size. Double-click downloads it
// in the browser, right-click opens its menu.
import { computed } from "vue";
import type { Release, ReleaseFile } from "@/api";
import { formatSize } from "@/cloneOptions";
import { t } from "@/i18n";
import { openReleaseFileMenu } from "@/menus";
import { useGithubStore } from "@/stores/github";
import FileIcon from "@/components/files/row/FileIcon.vue";
import RowName from "@/components/ui/RowName.vue";
import SidebarRow from "./SidebarRow.vue";

const props = defineProps<{ release: Release; file: ReleaseFile }>();
const github = useGithubStore();

const size = computed(() => (props.file.size === null ? "" : formatSize(props.file.size)));
const title = computed(() => {
  const f = props.file;
  const facts = [
    size.value,
    f.downloads === null ? "" : f.downloads ? t("forge.release.downloads", { n: f.downloads }, f.downloads) : t("forge.release.notDownloaded"),
  ].filter(Boolean);
  return [f.name, facts.join(", "), t("forge.release.fileHint")].filter(Boolean).join("\n");
});
</script>

<template>
  <SidebarRow
    class="release-file"
    :depth="1"
    :title="title"
    @dblclick="github.open(file.url)"
    @contextmenu.prevent.stop="openReleaseFileMenu(release, file, $event.clientX, $event.clientY)"
  >
    <FileIcon :path="file.name" />
    <RowName>{{ file.name }}</RowName>
    <span class="size muted">{{ size }}</span>
  </SidebarRow>
</template>

<style scoped>
.size {
  flex: none;
  font-size: var(--fs-xs);
  font-variant-numeric: tabular-nums;
}
</style>
