<script setup lang="ts">
// Box: shown before a commit only when something about it is off: the author, a protected branch,
// line endings or whitespace that change whole files, large or generated files, names that change
// only in capitals. Commit anyway, or on a new branch when the branch is the matter.
import { GitBranchPlusIcon, GitCommitHorizontalIcon } from "@lucide/vue";
import { computed } from "vue";
import { formatSize } from "@/cloneOptions";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { useChangesVM } from "@/viewmodels/changes";
import Button from "@/components/ui/Button.vue";
import DialogShell from "@/components/ui/dialog/DialogShell.vue";
import CancelButton from "../shared/CancelButton.vue";
import ConflictFiles from "../shared/ConflictFiles.vue";
import WarningNote from "../shared/WarningNote.vue";

const props = defineProps<{ request: DialogRequest<"commitCheck"> }>();
const r = props.request.check.receipt;
const branch = props.request.check.protectedBranch;

const author = computed(() => {
  const a = r.author;
  if (!a) return "";
  if (!a.email) return t("dialogs.commitCheck.noAuthor");
  const who = { name: a.name, email: a.email };
  return a.expected
    ? t("dialogs.commitCheck.author", { ...who, label: a.expected.label, theirName: a.expected.name, theirEmail: a.expected.email, login: a.expected.login })
    : t("dialogs.commitCheck.unknownAuthor", who);
});
const files = ([
  { kind: "lineEndings", list: r.lineEndings },
  { kind: "whitespace", list: r.whitespace },
  { kind: "large", list: r.large.map((f) => `${f.path} (${formatSize(f.size)})`) },
  { kind: "generated", list: r.generated },
  { kind: "caseOnly", list: r.caseOnly.map((c) => t(c.both ? "dialogs.commitCheck.both" : "dialogs.commitCheck.renamed", { from: c.from, to: c.to })) },
] as const).filter((f) => f.list.length);
/** More files than this are counted. */
const SHOWN = 8;
const cut = (list: readonly string[]) => (list.length > SHOWN ? [...list.slice(0, SHOWN), t("dialogs.commitCheck.more", list.length - SHOWN)] : [...list]);

const close = () => useDialogsStore().close(props.request);
function commit(here: boolean) {
  close();
  void useChangesVM().plan.commitAnyway(props.request.check, here);
}
</script>

<template>
  <DialogShell :title="t('dialogs.commitCheck.title')" :width="35" @close="close">
    <WarningNote v-if="branch">{{ t("dialogs.commitCheck.protected", { branch }) }}</WarningNote>
    <WarningNote v-if="author"><p class="[overflow-wrap:anywhere]">{{ author }}</p></WarningNote>
    <ConflictFiles v-for="f in files" :key="f.kind" :message="t(`dialogs.commitCheck.${f.kind}`, f.list.length)" :files="cut(f.list)" />
    <template #note>{{ t("dialogs.commitCheck.note") }}</template>
    <template #footer>
      <CancelButton @click="close" />
      <Button v-if="branch" @click="commit(false)"><GitBranchPlusIcon :size="14" aria-hidden="true" />{{ t("dialogs.commitCheck.newBranch") }}</Button>
      <Button variant="primary" @click="commit(true)"><GitCommitHorizontalIcon :size="14" aria-hidden="true" />{{ t("dialogs.commitCheck.anyway") }}</Button>
    </template>
  </DialogShell>
</template>
