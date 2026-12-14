<script setup lang="ts">
// Box: the GitHub account that creates the repository, with its avatar.
import { t } from "@/i18n";
import AvatarImg from "@/components/ui/AvatarImg.vue";
import DialogField from "../shared/DialogField.vue";
import DialogSelect from "../shared/DialogSelect.vue";
import { usePublish } from "./publish";

const p = usePublish();
</script>

<template>
  <DialogField :label="t('dialogs.publish.account')">
    <span class="row">
      <AvatarImg :login="p.account" :size="1.25" />
      <DialogSelect v-model="p.account" class="grow" :disabled="p.busy || !p.accounts.length">
        <option v-for="a in p.accounts" :key="a" :value="a">{{ a }}</option>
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

.grow {
  flex: 1;
}
</style>
