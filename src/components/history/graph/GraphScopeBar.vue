<script setup lang="ts">
// Box: above the graph while it does not show every branch: that it shows only this one, or how
// many are hidden (a click lists them), and a button that brings all of them back.
import { EyeOffIcon, FocusIcon } from "@lucide/vue";
import { computed } from "vue";
import { t } from "@/i18n";
import { openHiddenMenu } from "@/menus";
import { useBranchesVM } from "@/viewmodels/branches";
import { useHistoryVM } from "@/viewmodels/history";
import Button from "@/components/ui/Button.vue";

const scope = useHistoryVM().scope;
const branches = useBranchesVM();

const branch = computed(() => branches.branchInfo?.head ?? t("history.scope.detached"));
</script>

<template>
  <div v-if="scope.only || scope.hidden.length" class="scope-bar flex items-center gap-5 py-2 px-8 border-b border-border bg-bg-subtle text-12 text-muted">
    <template v-if="scope.only">
      <FocusIcon class="flex-none" :size="13" aria-hidden="true" />
      <span class="min-w-0 truncate" :title="t('history.scope.onlyTitle')">{{ t("history.scope.only", { branch }) }}</span>
      <Button variant="link" class="flex-none ml-auto" @click="scope.setOnly(false)">{{ t("history.scope.all") }}</Button>
    </template>
    <template v-else>
      <EyeOffIcon class="flex-none" :size="13" aria-hidden="true" />
      <Button variant="link" class="min-w-0 truncate" :title="t('history.scope.hiddenTitle')" @click="openHiddenMenu($event.clientX, $event.clientY)">
        {{ t("history.scope.hidden", { n: scope.hidden.length }, scope.hidden.length) }}
      </Button>
      <Button variant="link" class="flex-none ml-auto" @click="scope.showAll()">{{ t("history.scope.show") }}</Button>
    </template>
  </div>
</template>
