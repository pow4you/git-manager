<script setup lang="ts">
// Element: stages the files of a row (one file, or all below a folder), or unstages them once all
// are staged; half ticked while some are.
import { computed } from "vue";
import type { TreeFile } from "@/fileTree";
import { checkOf } from "@/fileTree";
import { t } from "@/i18n";
import { useTree } from "../treeContext";

const props = defineProps<{ files: TreeFile[]; folder?: boolean }>();
const tree = useTree();

const check = computed(() => checkOf(props.files));
const title = computed(() =>
  props.folder ? (check.value === "all" ? t("files.unstageFolder") : t("files.stageFolder")) : undefined,
);
</script>

<template>
  <input
    type="checkbox"
    :checked="check === 'all'"
    :indeterminate="check === 'partial'"
    :disabled="tree.busy"
    :title="title"
    @click.stop
    @change="tree.toggle(props.files)"
  />
</template>

<style scoped>
input {
  flex: none;
  margin: 0;
}
</style>
