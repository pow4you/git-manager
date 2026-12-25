<script setup lang="ts">
// Box: the bar at the top: which repository and branch, the search field, then the actions on them, the account
// and Settings. Every control in here is a ToolbarButton. Without a repository the whole bar is
// there with the repository's actions greyed out, so the account and Settings can be set up first.
import { ArrowUpFromLineIcon, CloudUploadIcon, RefreshCwIcon, Redo2Icon, SettingsIcon, ShuffleIcon, SquareArrowOutUpRightIcon, Undo2Icon } from "@lucide/vue";
import { t } from "@/i18n";
import { useDialogsStore } from "@/stores/dialogs";
import { useForgeVM } from "@/viewmodels/forge";
import { useRepositoriesVM } from "@/viewmodels/repositories";
import { useUiStore } from "@/stores/ui";
import { useUndoVM } from "@/viewmodels/undo";
import BranchSwitcher from "./branch/BranchSwitcher.vue";
import AccountButton from "./buttons/AccountButton.vue";
import PullButton from "./buttons/PullButton.vue";
import SearchBar from "./buttons/SearchBar.vue";
import ToolbarCount from "./buttons/ToolbarCount.vue";
import RepoSwitcher from "./repo/RepoSwitcher.vue";
import ToolbarButton from "./ToolbarButton.vue";
import { useAppVM } from "@/viewmodels/app";
import { useBranchesVM } from "@/viewmodels/branches";
import { useSyncVM } from "@/viewmodels/sync";
import { useRewriteVM } from "@/viewmodels/rewrite";
import {
  openAccountMenu,
  openPublishMenu,
  openPullMenu,
  openPushMenu,
  openRepoOpenInMenu,
  openReshapeMenu,
  openSettingsMenu,
  openSyncMenu,
  openUndoMenu,
} from "@/menus";

const dialogs = useDialogsStore();
const forge = useForgeVM();
const rewrite = useRewriteVM();
const sync = useSyncVM();
const branches = useBranchesVM();
const repos = useRepositoriesVM();
const settings = useAppVM();
const ui = useUiStore();
const undoVM = useUndoVM();

/** Title of the repository's actions while none is open. */
const noRepo = t("toolbar.noRepo");

/** Groups: repository and branch | staying in sync | working on the branch | who and Settings. */
const SEP = "flex-none w-px h-21 mx-3 bg-border";
</script>

<template>
  <header data-surface="toolbar" class="@container/toolbar flex flex-none items-center gap-5 h-bar px-13 border-b border-border">
    <RepoSwitcher />
    <BranchSwitcher v-if="repos.current" />
    <SearchBar />
    <!-- Sync, Pull, Push (and Publish) as one white control split by hairlines: several actions,
         one tool. Each is a segment (ToolbarButton draws the hairline). Push fills its whole
         segment with the accent when there is something to push. -->
    <div
      class="flex flex-none items-stretch h-tool overflow-hidden rounded-8 bg-(--toolbar-control) shadow-[0_0_0_0.0625rem_color-mix(in_srgb,var(--text)_6%,transparent),0_0.0625rem_0.125rem_color-mix(in_srgb,var(--text)_12%,transparent)]"
    >
      <!-- Fetches every remote, reloads, and updates pull requests and checks. The app also
           syncs on its own (useAutoSync); this is for "now, please". -->
      <ToolbarButton
        segment
        :label="sync.fetching ? t('toolbar.syncing') : t('toolbar.sync')"
        collapse="late"
        :disabled="!repos.current || sync.fetching"
        :title="repos.current ? t('toolbar.syncTitle') : noRepo"
        @click="sync.syncNow"
        @contextmenu.prevent.stop="openSyncMenu($event.clientX, $event.clientY)"
      >
        <template #lead>
          <RefreshCwIcon
            class="flex-none"
            :class="sync.fetching && 'animate-spin motion-reduce:animate-none'"
            :size="15"
            :stroke-width="1.75"
            aria-hidden="true"
          />
        </template>
      </ToolbarButton>
      <PullButton v-if="repos.current" segment @contextmenu.prevent.stop="openPullMenu($event.clientX, $event.clientY)" />
      <ToolbarButton
        v-if="repos.current && branches.headBranch && forge.canPush"
        segment
        :icon="ArrowUpFromLineIcon"
        :primary="branches.headBranch.ahead > 0"
        :disabled="rewrite.busy || rewrite.opBlocked"
        :title="t('toolbar.pushTitle', { remote: forge.pushRemote ?? '', branch: branches.headBranch.branch })"
        :label="t('toolbar.push')"
        collapse="late"
        @click="forge.push(branches.headBranch.branch)"
        @contextmenu.prevent.stop="openPushMenu($event.clientX, $event.clientY)"
      >
        <template #trail>
          <ToolbarCount v-if="branches.headBranch.ahead">&uarr;{{ branches.headBranch.ahead }}</ToolbarCount>
          <ToolbarCount v-else-if="!branches.headBranch.upstream">{{ t("toolbar.pushNew") }}</ToolbarCount>
        </template>
      </ToolbarButton>
      <!-- While the repository has no remote. -->
      <ToolbarButton
        v-if="repos.current && branches.headBranch && forge.canPublish"
        segment
        :icon="CloudUploadIcon"
        :label="t('toolbar.publish')"
        :disabled="rewrite.busy || rewrite.opBlocked"
        :title="t('toolbar.publishTitle')"
        @click="dialogs.open('publish')"
        @contextmenu.prevent.stop="openPublishMenu($event.clientX, $event.clientY)"
      />
    </div>
    <span :class="SEP" aria-hidden="true" />
    <ToolbarButton
      v-if="undoVM.undoWhat"
      :icon="Undo2Icon"
      :label="t('toolbar.undo')"
      collapse
      :disabled="rewrite.busy"
      :title="t('toolbar.undoTitle', { what: undoVM.undoWhat })"
      @click="undoVM.undo"
      @contextmenu.prevent.stop="openUndoMenu($event.clientX, $event.clientY)"
    />
    <ToolbarButton
      v-if="undoVM.redoWhat"
      :icon="Redo2Icon"
      :label="t('toolbar.redo')"
      collapse
      :disabled="rewrite.busy"
      :title="t('toolbar.redoTitle', { what: undoVM.redoWhat })"
      @click="undoVM.redo"
      @contextmenu.prevent.stop="openUndoMenu($event.clientX, $event.clientY)"
    />
    <ToolbarButton
      :icon="ShuffleIcon"
      :label="t('toolbar.reshape')"
      collapse
      :disabled="!repos.current || !branches.branchInfo?.head || rewrite.op?.kind !== 'none'"
      :title="repos.current ? t('toolbar.reshapeTitle') : noRepo"
      @click="rewrite.reshape(null)"
      @contextmenu.prevent.stop="openReshapeMenu($event.clientX, $event.clientY)"
    />
    <ToolbarButton
      :icon="SquareArrowOutUpRightIcon"
      :label="t('toolbar.openInIde', { ide: settings.ideName })"
      :short="t('toolbar.open')"
      :disabled="!repos.current"
      :title="repos.current ? t('toolbar.openInIdeTitle', { ide: settings.ideName }) : noRepo"
      @click="settings.openRepoInIde()"
      @contextmenu.prevent.stop="openRepoOpenInMenu($event.clientX, $event.clientY)"
    />
    <span :class="SEP" aria-hidden="true" />
    <AccountButton @contextmenu.prevent.stop="openAccountMenu($event.clientX, $event.clientY)" />
    <ToolbarButton
      :icon="SettingsIcon"
      :label="t('toolbar.settings')"
      icon-only
      :pressed="ui.view === 'settings'"
      data-settings-toggle
      :title="t('toolbar.settings')"
      @click="ui.toggleSettings"
      @contextmenu.prevent.stop="openSettingsMenu($event.clientX, $event.clientY)"
    />
  </header>
</template>
