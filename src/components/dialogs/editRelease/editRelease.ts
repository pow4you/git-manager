import { computed, onMounted, reactive, ref } from "vue";
import type { ReleaseText } from "@/gateway/forge";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { useForgeVM } from "@/viewmodels/forge";
import { useRepositoriesVM } from "@/viewmodels/repositories";
import { dialogTask } from "../shared/dialogContext";
import { typedText } from "../shared/typedText";

/** Edit release: its title, notes and pre-release mark, read from the forge when the dialog opens,
 * so what someone changed there meanwhile is not lost. */
export function useEditRelease(request: DialogRequest<"editRelease">) {
  const dialogs = useDialogsStore();
  const forge = useForgeVM();
  const release = request.release;
  const close = () => dialogs.close(request);

  /** The text as the forge has it; null until it is read. */
  const now = ref<ReleaseText | null>(null);
  const kept = typedText<ReleaseText>("editRelease", useRepositoriesVM().current?.path ?? "", release.tag);
  const name = ref("");
  const notes = ref("");
  const prerelease = ref(false);
  /** GitLab has no pre-release mark. */
  const hasPrerelease = forge.status?.repo?.kind !== "gitlab";

  function fill(text: ReleaseText) {
    name.value = text.name;
    notes.value = text.notes;
    prerelease.value = text.prerelease;
  }
  const changed = computed(
    () => !!now.value && (name.value !== now.value.name || notes.value !== now.value.notes || prerelease.value !== now.value.prerelease),
  );
  kept.follow(() => {
    if (!now.value) return kept.saved;
    return changed.value ? { name: name.value, notes: notes.value, prerelease: prerelease.value } : null;
  });
  function startOver() {
    kept.restored.value = false;
    if (now.value) fill(now.value);
  }

  const loading = ref(true);
  const task = dialogTask();
  onMounted(async () => {
    await task.run(async () => {
      const text = await forge.releaseText(release);
      fill(kept.saved ?? text);
      now.value = text;
    });
    loading.value = false;
  });

  const canSave = computed(() => changed.value && !task.busy.value);

  function submit() {
    if (!canSave.value) return;
    const edit = { id: release.id, tag: release.tag, name: name.value, notes: notes.value, prerelease: prerelease.value };
    return task.run(() =>
      forge.saveRelease(edit, () => {
        kept.used();
        close();
      }),
    );
  }

  return reactive({
    release,
    now,
    name,
    notes,
    prerelease,
    hasPrerelease,
    restored: kept.restored,
    startOver,
    loading,
    busy: task.busy,
    error: task.error,
    canSave,
    close,
    submit,
  });
}
