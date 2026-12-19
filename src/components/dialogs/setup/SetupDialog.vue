<script setup lang="ts">
// Box: at start, what Git Manager needs and did not ask for: a missing tool (git, Git Credential
// Manager) with Install, a new Git Manager with Download. "Not now" skips what is shown until a
// newer version; missing git is offered at every start.
//
// When an install fails the dialog shakes, the title says so, the row offers Retry and the
// download page (opened in the browser), and git's or winget's own message is small at the bottom.
import { CheckIcon, DownloadIcon, SquareArrowOutUpRightIcon, XIcon } from "@lucide/vue";
import { computed } from "vue";
import { openUrl } from "@tauri-apps/plugin-opener";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import type { Offer } from "@/stores/updates";
import { useUpdatesStore } from "@/stores/updates";
import Button from "@/components/ui/Button.vue";
import DialogShell from "@/components/ui/dialog/DialogShell.vue";

const props = defineProps<{ request: DialogRequest<"setup"> }>();
const dialogs = useDialogsStore();
const updates = useUpdatesStore();

// What was offered when the dialog opened; an offer resolved by an install drops out.
const shown = updates.unasked.map((o) => o.key);
const offers = computed(() => updates.unasked.filter((o) => shown.includes(o.key)));
const missing = computed(() => offers.value.some((o) => o.kind === "missing"));

/** The failed tool's offer, while its last install failed. */
const failedOffer = computed(() => offers.value.find((o) => o.tool && o.tool.id === updates.failed) ?? null);
const error = computed(() => (failedOffer.value && updates.message?.error ? updates.message.text : null));
const failedTitle = computed(() =>
  failedOffer.value?.kind === "missing" ? t("dialogs.setup.installFailed") : t("dialogs.setup.updateFailed"),
);

function text(o: Offer) {
  if (o.kind === "app") {
    const app = updates.status!.app;
    return t("dialogs.setup.appNewer", { latest: app.latest ?? "", version: app.version });
  }
  return o.tool!.id === "git" ? t("dialogs.setup.missingGit") : t("dialogs.setup.missingGcm");
}

function close(skip: boolean) {
  if (updates.installing) return;
  if (skip) updates.dismiss(offers.value);
  dialogs.close(props.request);
}
</script>

<template>
  <DialogShell
    :title="missing ? t('dialogs.setup.title') : t('dialogs.setup.updatesTitle')"
    :failed-title="failedTitle"
    :error="error"
    :busy="!!updates.installing"
    :width="34"
    @close="close(true)"
  >
    <ul class="flex flex-col gap-8 m-0 p-0 list-none">
      <li v-for="o in offers" :key="o.key" class="flex items-center gap-13 justify-between">
        <span :class="o.kind === 'missing' && 'text-danger'">{{ text(o) }}</span>
        <span class="flex flex-none gap-5">
          <Button v-if="o.kind === 'app'" variant="primary" @click="openUrl(updates.status!.app.url!)">
            <DownloadIcon :size="14" aria-hidden="true" />
            {{ t("dialogs.setup.download") }}
          </Button>
          <template v-else>
            <!-- After a failure the way out comes first: the download page, in the browser. -->
            <Button v-if="updates.failed === o.tool!.id || !o.tool!.canInstall" :variant="o.tool!.canInstall ? 'primary' : undefined" @click="openUrl(o.tool!.page)">
              <SquareArrowOutUpRightIcon :size="14" aria-hidden="true" />
              {{ t("dialogs.setup.downloadPage") }}
            </Button>
            <Button
              v-if="o.tool!.canInstall"
              :variant="updates.failed === o.tool!.id ? undefined : 'primary'"
              :disabled="!!updates.installing"
              @click="updates.install(o.tool!.id)"
            >
              <DownloadIcon :size="14" aria-hidden="true" />
              {{
                updates.installing === o.tool!.id
                  ? t("dialogs.setup.installing")
                  : updates.failed === o.tool!.id
                    ? t("dialogs.setup.retry")
                    : t("dialogs.setup.install")
              }}
            </Button>
          </template>
        </span>
      </li>
    </ul>
    <p v-if="updates.installing" class="mt-13 text-12 text-muted">{{ t("settings.updates.installingNote") }}</p>
    <p v-else-if="updates.message && !updates.message.error" class="mt-13 text-ok">{{ updates.message.text }}</p>
    <template #note>{{ t("dialogs.setup.note") }}</template>
    <template #footer>
      <Button v-if="offers.length" :disabled="!!updates.installing" @click="close(true)"><XIcon :size="14" aria-hidden="true" />{{ t("dialogs.setup.notNow") }}</Button>
      <Button v-else variant="primary" @click="close(false)"><CheckIcon :size="14" aria-hidden="true" />{{ t("dialogs.setup.done") }}</Button>
    </template>
  </DialogShell>
</template>
