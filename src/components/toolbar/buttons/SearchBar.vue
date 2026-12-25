<script setup lang="ts">
// Element: the search field in the middle of the toolbar. It only looks like one: a click opens search
// everything, which grows out of it (src/searchMotion.ts). An icon where there is no room for more.
import { SearchIcon } from "@lucide/vue";
import { t } from "@/i18n";
import { shortcutLabel } from "@/shortcuts";
import { useHistoryVM } from "@/viewmodels/history";
import { useRepositoriesVM } from "@/viewmodels/repositories";
import ToolbarButton from "../ToolbarButton.vue";

const repos = useRepositoriesVM();
const search = useHistoryVM().search;
</script>

<template>
  <div class="@container/search flex flex-1 justify-center min-w-tool mx-5">
    <!-- Out of sight while the search it turned into is open. -->
    <ToolbarButton
      class="flex-1 justify-start gap-5 max-w-[24rem] px-8 text-muted bg-(--toolbar-control) hover:enabled:bg-(--toolbar-control) hover:enabled:text-fg shadow-[0_0_0_0.0625rem_color-mix(in_srgb,var(--text)_6%,transparent),0_0.0625rem_0.125rem_color-mix(in_srgb,var(--text)_12%,transparent)] transition-opacity duration-111 @max-[10em]/search:flex-none @max-[10em]/search:w-tool @max-[10em]/search:px-0 @max-[10em]/search:justify-center"
      :class="{ 'opacity-0': search.open }"
      data-search-bar
      :disabled="!repos.current"
      :title="repos.current ? t('toolbar.searchTitle', { shortcut: shortcutLabel('search') }) : t('toolbar.noRepo')"
      :aria-label="t('search.title')"
      @click="search.toggle()"
    >
      <template #lead><SearchIcon class="flex-none" :size="14" aria-hidden="true" /></template>
      <template #trail>
        <span class="@max-[10em]/search:hidden">{{ t("toolbar.search") }}</span>
        <kbd class="ml-auto font-[family-name:inherit] text-10 @max-[15em]/search:hidden">{{ shortcutLabel("search") }}</kbd>
      </template>
    </ToolbarButton>
  </div>
</template>
