<script setup lang="ts">
// Box: what is worth a look before a push: a protected branch, another address than it is fetched
// from, large and binary files, and lines that look like a credential, each with a link that
// shows it in the code and a way to say that it is fine. Nothing when there is nothing to say.
import { CheckIcon } from "@lucide/vue";
import { computed, ref } from "vue";
import { formatSize } from "@/cloneOptions";
import { shortSha } from "@/format";
import { t } from "@/i18n";
import { useForgeVM } from "@/viewmodels/forge";
import Button from "@/components/ui/Button.vue";
import type { Outgoing } from "./outgoing";
import SecretCode from "./SecretCode.vue";
import WarningNote from "./WarningNote.vue";

const props = defineProps<{ outgoing: Outgoing }>();
const forge = useForgeVM();
const r = computed(() => props.outgoing.receipt);
/** The finding whose code is shown. */
const opened = ref("");
const large = computed(() => r.value?.files.filter((f) => f.large) ?? []);
const binary = computed(() => r.value?.files.filter((f) => !f.large) ?? []);
const binaryNames = computed(() => {
  const names = binary.value.slice(0, 4).map((f) => f.path).join(", ");
  return binary.value.length > 4 ? t("dialogs.receipt.andMore", { names, n: binary.value.length - 4 }) : names;
});
</script>

<template>
  <div v-if="r" class="outgoing">
    <WarningNote v-if="outgoing.protectedBy">
      {{ t(`dialogs.outgoing.protected.${outgoing.protectedBy}`, { branch: r.remoteBranch, ...forge.words }) }}
    </WarningNote>
    <WarningNote v-if="r.fetchUrl">
      <p class="[overflow-wrap:anywhere]">{{ t("dialogs.outgoing.otherAddress", { remote: r.remote, url: r.url, fetchUrl: r.fetchUrl }) }}</p>
    </WarningNote>
    <WarningNote v-if="outgoing.findings.length">
      <p>{{ t("dialogs.outgoing.secrets", outgoing.findings.length) }}</p>
      <ul class="list-none m-0 p-0 overflow-auto" :class="opened ? 'max-h-[18rem]' : 'max-h-[9rem]'">
        <li v-for="f in outgoing.findings" :key="f.id">
          <div class="flex items-center gap-8 min-w-0">
            <span class="flex-1 min-w-0 truncate" :title="t('dialogs.outgoing.secretTitle', { path: f.path, line: f.line, commit: shortSha(f.commit) })">
              {{ f.kind }} <span class="font-mono text-12">{{ f.excerpt }}</span>
              <span class="ml-8 text-12 text-muted">{{ f.path }}:{{ f.line }}</span>
            </span>
            <Button type="button" variant="link" class="text-12" :title="t('dialogs.outgoing.openTitle')" :aria-expanded="opened === f.id" @click="opened = opened === f.id ? '' : f.id">
              {{ t(opened === f.id ? "dialogs.outgoing.close" : "dialogs.outgoing.open") }}
            </Button>
            <Button type="button" variant="quiet" class="text-12" :title="t('dialogs.outgoing.fineTitle')" @click="outgoing.dismiss(f.id)">
              <CheckIcon :size="13" aria-hidden="true" />{{ t("dialogs.outgoing.fine") }}
            </Button>
          </div>
          <SecretCode v-if="opened === f.id" :finding="f" />
        </li>
      </ul>
    </WarningNote>
    <WarningNote v-if="large.length">
      <p>{{ t("dialogs.outgoing.large", large.length) }}</p>
      <ul class="m-0 pl-21 max-h-[7rem] overflow-auto">
        <li v-for="f in large" :key="f.path"><span class="font-mono text-12">{{ f.path }}</span> {{ formatSize(f.size) }}</li>
      </ul>
    </WarningNote>
    <p v-if="binary.length" class="text-12 text-muted [overflow-wrap:anywhere]">{{ t("dialogs.outgoing.binary", { names: binaryNames }, binary.length) }}</p>
    <p v-if="r.scanned < r.newCommits" class="text-12 text-muted">{{ t("dialogs.outgoing.scanned", { scanned: r.scanned, all: r.newCommits }) }}</p>
  </div>
</template>
