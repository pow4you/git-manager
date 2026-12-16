<script setup lang="ts">
// Box: the GitHub account that creates the repository, with its avatar.
import { t } from "@/i18n";
import AvatarImg from "@/components/ui/AvatarImg.vue";
import DialogField from "../shared/DialogField.vue";
import DialogSelect from "../shared/DialogSelect.vue";
import { usePublish } from "./publish";
import SelectOption from "@/components/ui/SelectOption.vue";

const p = usePublish();
</script>

<template>
  <DialogField :label="t('dialogs.publish.account')">
    <span class="row">
      <AvatarImg :login="p.account" :size="1.25" />
      <DialogSelect v-model="p.account" class="wide" :disabled="p.busy || !p.accounts.length">
        <SelectOption v-for="a in p.accounts" :key="a" :value="a">{{ a }}</SelectOption>
      </DialogSelect>
    </span>
  </DialogField>
</template>

<style scoped>
.row {
  display: flex;
  align-items: center;
  gap: var(--s8);
}

.wide {
  flex: 1;
}
</style>
