<script setup lang="ts">
// Box: at start, what Git Manager offers: missing tools (git, Git Credential Manager) and new
// versions of them and of Git Manager, each with Install, Update or Download. "Not now" skips
// what is shown until a newer version; missing git is offered at every start.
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
const shown = updates.pending.map((o) => o.key);
const offers = computed(() => updates.pending.filter((o) => shown.includes(o.key)));
const missing = computed(() => offers.value.some((o) => o.kind === "missing"));

function text(o: Offer) {
  const tool = o.tool;
  if (o.kind === "app") {
    const app = updates.status!.app;
    return t("dialogs.setup.appNewer", { latest: app.latest ?? "", version: app.version });
  }
  if (o.kind === "missing") return tool!.id === "git" ? t("dialogs.setup.missingGit") : t("dialogs.setup.missingGcm");
  if (tool!.desktopCopy) return t("dialogs.setup.desktopCopy");
  return t("dialogs.setup.toolNewer", { name: tool!.name, latest: tool!.latest ?? "", version: tool!.version ?? "" });
}

function close(skip: boolean) {
  if (updates.installing) return;
  if (skip) updates.dismiss(offers.value);
  dialogs.close(props.request);
}
</script>

<template>
  <DialogShell :title="missing ? t('dialogs.setup.title') : t('dialogs.setup.updatesTitle')" :busy="!!updates.installing" :width="32" @close="close(true)">
    <ul class="flex flex-col gap-8 m-0 p-0 list-none">
      <li v-for="o in offers" :key="o.key" class="flex items-center gap-13 justify-between">
        <span :class="o.kind === 'missing' && 'text-danger'">{{ text(o) }}</span>
        <Button v-if="o.kind === 'app'" variant="primary" class="flex-none" @click="openUrl(updates.status!.app.url!)">
          {{ t("dialogs.setup.download") }}
        </Button>
        <Button
          v-else-if="o.tool!.canInstall"
          variant="primary"
          class="flex-none"
          :disabled="!!updates.installing"
          @click="updates.install(o.tool!.id)"
        >
          {{
            updates.installing === o.tool!.id
              ? t("dialogs.setup.installing")
              : o.kind === "missing" || o.tool!.desktopCopy
                ? t("dialogs.setup.install")
                : t("dialogs.setup.update")
          }}
        </Button>
        <Button v-else class="flex-none" @click="openUrl(o.tool!.page)">{{ t("dialogs.setup.downloadPage") }}</Button>
      </li>
    </ul>
    <p v-if="updates.installing" class="mt-13 text-12 text-muted">{{ t("settings.updates.installingNote") }}</p>
    <p v-if="updates.message" class="mt-13 whitespace-pre-wrap select-text" :class="updates.message.error && 'text-danger'">
      {{ updates.message.text }}
    </p>
    <template #note>{{ t("dialogs.setup.note") }}</template>
    <template #footer>
      <Button v-if="offers.length" :disabled="!!updates.installing" @click="close(true)">{{ t("dialogs.setup.notNow") }}</Button>
      <Button v-else variant="primary" @click="close(false)">{{ t("dialogs.setup.done") }}</Button>
    </template>
  </DialogShell>
</template>
