<script setup lang="ts">
// Box: the repository dropdown: the open repository's name, and the repository picker.
import { ChevronDownIcon } from "@lucide/vue";
import { t } from "@/i18n";
import { openCurrentRepoMenu } from "@/menus";
import { useRepositoriesVM } from "@/viewmodels/repositories";
import Dropdown from "@/components/ui/Dropdown.vue";
import ToolbarButton from "../ToolbarButton.vue";
import RepoPicker from "./RepoPicker.vue";

const repos = useRepositoriesVM();
const picker = repos.picker;
</script>

<template>
  <!-- Opening clears the search and looks at the repositories again (picker.show). -->
  <Dropdown :open="picker.open" @update:open="(o) => (o ? picker.show() : picker.close())">
    <template #button>
      <!-- Toolbar padding (13 px) + gap (8 px) + this = the sidebar edge, where the next separator sits. -->
      <ToolbarButton class="w-[calc(var(--sidebar-width)_-_var(--s13)_-_var(--s8))]" :open="picker.open" @contextmenu.prevent.stop="openCurrentRepoMenu($event.clientX, $event.clientY)">
        <!-- The label goes first when the toolbar runs out of room. -->
        <template #lead>
          <span class="flex-none text-10 font-normal text-muted @max-[60rem]/toolbar:hidden">{{ t("toolbar.repo.label") }}</span>
        </template>
        <span class="min-w-0 truncate font-semibold">{{ repos.current?.name ?? t("toolbar.repo.none") }}</span>
        <template #trail>
          <ChevronDownIcon class="flex-none ml-auto opacity-70" :size="14" :stroke-width="2" aria-hidden="true" />
        </template>
      </ToolbarButton>
    </template>
    <RepoPicker />
  </Dropdown>
</template>
