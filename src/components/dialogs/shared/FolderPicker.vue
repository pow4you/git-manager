<script setup lang="ts">
// Box: the top-level folders of a repository with their file counts, to pick which to check out,
// and how many files the checkout writes (the top-level files always come along).
import { computed } from "vue";
import type { CloneFolders } from "@/api";
import { t } from "@/i18n";
import ItemCount from "@/components/ui/ItemCount.vue";
import FolderGlyph from "@/components/ui/tree/FolderGlyph.vue";
import FilterInput from "@/components/ui/FilterInput.vue";

const props = defineProps<{ folders: CloneFolders; disabled?: boolean }>();
const picked = defineModel<string[]>({ required: true });
const query = defineModel<string>("query", { default: "" });

const shown = computed(() => {
  const q = query.value.trim().toLowerCase();
  return q ? props.folders.folders.filter((f) => f.name.toLowerCase().includes(q)) : props.folders.folders;
});
const files = computed(
  () => props.folders.rootFiles + props.folders.folders.filter((f) => picked.value.includes(f.name)).reduce((n, f) => n + f.files, 0),
);
const total = computed(() => props.folders.rootFiles + props.folders.folders.reduce((n, f) => n + f.files, 0));

function toggle(name: string, on: boolean) {
  picked.value = on ? [...picked.value, name].sort() : picked.value.filter((n) => n !== name);
}
</script>

<template>
  <div class="folder-picker">
    <FilterInput autofocus v-if="folders.folders.length > 13" v-model="query" :placeholder="t('dialogs.clone.folders.filter')" />
    <ul class="mt-5 mx-0 mb-8 p-0 list-none max-h-[calc(var(--row-height)*11)] overflow-auto border border-border rounded-8">
      <li v-for="f in shown" :key="f.name">
        <label class="flex items-center gap-5 h-row py-0 px-8 hover:bg-bg-hover">
          <input type="checkbox" :checked="picked.includes(f.name)" :disabled="disabled" @change="toggle(f.name, ($event.target as HTMLInputElement).checked)" />
          <FolderGlyph :open="picked.includes(f.name)" />
          <span class="flex-1 min-w-0 truncate">{{ f.name }}</span>
          <ItemCount :count="f.files" />
        </label>
      </li>
    </ul>
    <p class="text-12 text-muted">
      {{ t("dialogs.clone.folders.writes", { files: files.toLocaleString(), total: total.toLocaleString() }) }}
    </p>
  </div>
</template>
