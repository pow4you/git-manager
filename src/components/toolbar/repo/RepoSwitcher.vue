<script setup lang="ts">
// Box: the repository dropdown: the open repository's name; in it, buttons to add an existing
// repository, start one or clone one, then the list to switch.
import { ChevronDownIcon } from "@lucide/vue";
import { ref } from "vue";
import { t } from "@/i18n";
import { useRepositoriesVM } from "@/viewmodels/repositories";
import Dropdown from "@/components/ui/Dropdown.vue";
import ToolbarButton from "../ToolbarButton.vue";
import AddExistingButton from "./AddExistingButton.vue";
import CloneRepoButton from "./CloneRepoButton.vue";
import NewRepoButton from "./NewRepoButton.vue";
import RepoMenuItem from "./RepoMenuItem.vue";

const repos = useRepositoriesVM();
const open = ref(false);
</script>

<template>
  <Dropdown v-model:open="open">
    <template #button>
      <!-- Toolbar padding (13 px) + gap (8 px) + this = the sidebar edge, where the next separator sits. -->
      <ToolbarButton class="w-[calc(var(--sidebar-width)_-_var(--s13)_-_var(--s8))]" :open="open">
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
    <div class="menu animate-drop origin-(--reka-popover-content-transform-origin) z-20 w-[min(23.75rem,96vw)] max-h-[60vh] overflow-auto p-5 bg-bg border border-border rounded-8 shadow-pop">
      <div class="flex gap-5 mb-5 pt-2 px-5 pb-5 border-b border-border">
        <AddExistingButton />
        <NewRepoButton short />
        <CloneRepoButton />
      </div>
      <RepoMenuItem v-for="r in repos.list" :key="r.path" :repo="r" />
      <div v-if="repos.list.length === 0" class="py-5 px-8 text-muted">{{ t("toolbar.repo.empty") }}</div>
    </div>
  </Dropdown>
</template>
