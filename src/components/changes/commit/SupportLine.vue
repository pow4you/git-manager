<script setup lang="ts">
// Element: the line that mentions Git Manager at the end of the message, while Settings adds one,
// with a button that leaves it out of this commit.
import { XIcon } from "@lucide/vue";
import { t } from "@/i18n";
import Button from "@/components/ui/Button.vue";
import { useChangesVM } from "@/viewmodels/changes";

const changes = useChangesVM();
</script>

<template>
  <div v-if="changes.support.adding" class="flex items-center gap-5 pl-8 text-12 text-muted">
    <span class="flex-1 min-w-0 truncate" :title="t('changes.support.title', { line: changes.support.line })">{{ changes.support.line }}</span>
    <Button type="button" variant="quiet" icon :disabled="changes.busy" :title="t('changes.support.leaveOut')" :aria-label="t('changes.support.leaveOut')" @click="changes.support.adding = false">
      <XIcon :size="14" aria-hidden="true" />
    </Button>
  </div>
</template>
