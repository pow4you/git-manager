<script setup lang="ts">
// Element: next to an error that names a lock file a git program that stopped left behind
// (git cannot change the repository while it is there): Remove lock file, then "Try again".
// The backend refuses a lock a running program wrote just now.
import { LockOpenIcon } from "@lucide/vue";
import { computed, ref, watch } from "vue";
import { errorText, lockedFile } from "@/format";
import { t } from "@/i18n";
import { useRepositoriesVM } from "@/viewmodels/repositories";
import Button from "@/components/ui/Button.vue";
import { useChangesVM } from "@/viewmodels/changes";

const props = defineProps<{ error?: string | null }>();
const repos = useRepositoriesVM();
const lock = computed(() => lockedFile(props.error));
const state = ref<"idle" | "removing" | "removed">("idle");
const failure = ref<string | null>(null);
watch(lock, () => {
  state.value = "idle";
  failure.value = null;
});

async function remove() {
  if (!lock.value || !repos.current) return;
  state.value = "removing";
  failure.value = null;
  try {
    await useChangesVM().removeLock(lock.value);
    state.value = "removed";
  } catch (e) {
    failure.value = errorText(e);
    state.value = "idle";
  }
}
</script>

<template>
  <span v-if="lock" class="flex flex-col items-start gap-2">
    <span v-if="state === 'removed'" class="text-ok">{{ t("common.lock.removed") }}</span>
    <Button v-else variant="primary" :title="t('common.lock.title', { path: lock })" :disabled="state === 'removing'" @click="remove">
      <LockOpenIcon :size="14" aria-hidden="true" />
      {{ state === "removing" ? t("common.lock.removing") : t("common.lock.remove") }}
    </Button>
    <span class="text-12 font-mono [overflow-wrap:anywhere] select-text">{{ lock }}</span>
    <span v-if="failure" role="alert" class="text-12 text-danger">{{ failure }}</span>
  </span>
</template>
