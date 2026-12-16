<script setup lang="ts">
// Box: the filter over every section, with the button for the sidebar's menu. Escape clears it.
import { SearchIcon, XIcon } from "lucide-vue-next";
import { t } from "@/i18n";
import { useSidebarSectionsStore } from "@/stores/sidebarSections";
import IconButton from "@/components/ui/IconButton.vue";
import SectionsMenuButton from "./SectionsMenuButton.vue";

const sections = useSidebarSectionsStore();
</script>

<template>
  <div class="sidebar-filter">
    <label class="field">
      <SearchIcon :size="13" aria-hidden="true" class="icon" />
      <input
        v-model="sections.filter"
        :placeholder="t('sidebar.filter.placeholder')"
        :aria-label="t('sidebar.filter.placeholder')"
        spellcheck="false"
        @keydown.esc="sections.filter = ''"
      />
      <IconButton v-if="sections.filter" class="clear" :title="t('sidebar.filter.clear')" @click="sections.filter = ''">
        <XIcon :size="12" aria-hidden="true" />
      </IconButton>
    </label>
    <SectionsMenuButton />
  </div>
</template>

<style scoped>
.sidebar-filter {
  flex: none;
  display: flex;
  align-items: center;
  gap: var(--s3);
  padding: var(--s5) var(--s8) var(--s5) var(--s13);
}

.field {
  flex: 1;
  min-width: 0;
  display: flex;
  align-items: center;
  gap: var(--s3);
  height: var(--row-height);
  padding: 0 var(--s3) 0 var(--s5);
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
  background: var(--bg);
}

.field:focus-within {
  border-color: var(--accent);
}

.icon {
  flex: none;
  color: var(--text-muted);
}

input {
  flex: 1;
  min-width: 0;
  padding: 0;
  border: none;
  outline: none;
  background: transparent;
  font-size: var(--fs-sm);
}

.clear {
  width: 1.125rem;
  height: 1.125rem;
}
</style>
