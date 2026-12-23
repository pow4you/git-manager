import { computed, onBeforeUnmount, reactive, ref, watch } from "vue";
import type { Ref } from "vue";
import type { AttachCheck, Release, UploadProgress } from "@/gateway/forge";
import { errorText } from "@/format";
import { t } from "@/i18n";
import { useForgeVM } from "@/viewmodels/forge";
import { dialogContext } from "../shared/dialogContext";
import { newest } from "@/newest";

/** The checksum file the app can add (the backend's `CHECKSUMS`). */
export const CHECKSUMS = "SHA256SUMS";
/** The error an upload ends with when Stop is pressed. */
export const STOPPED = "Stopped.";

/**
 * Files picked on this computer for the release of `tag`: checked against the tag (HEAD, changed
 * tracked files, files older than its commit), the names they would replace, and their upload
 * with progress. Used by Attach files and by the New release dialog (`dialog` is its request);
 * call it in a dialog's setup.
 */
export function createFilesForm(dialog: { id: number }, tag: Ref<string>, existing: () => string[]) {
  const forge = useForgeVM();
  const paths = ref<string[]>([]);
  const check = ref<AttachCheck | null>(null);
  const checking = ref(false);
  const checksums = ref(false);
  const progress = ref<UploadProgress | null>(null);
  /** Why the picked files cannot be sent (one is not a file, say). */
  const problem = ref<string | null>(null);

  const token = newest();
  watch([paths, tag], async () => {
    const mine = token.begin();
    check.value = null;
    problem.value = null;
    if (!paths.value.length || !tag.value) return;
    checking.value = true;
    try {
      const c = await forge.checkReleaseFiles(tag.value, paths.value);
      if (mine()) check.value = c;
    } catch (e) {
      if (mine()) problem.value = errorText(e);
    } finally {
      if (mine()) checking.value = false;
    }
  });

  function addPaths(list: string[]) {
    paths.value = [...new Set([...paths.value, ...list])];
  }

  async function add() {
    addPaths(await forge.pickReleaseFiles());
  }

  /** Adds files dropped on the window while the calling component shows, unless `disabled`.
   * Answers whether some are over it now. */
  function takeDrops(disabled: () => boolean) {
    onBeforeUnmount(forge.takeDroppedFiles(dialog.id, (list) => !disabled() && addPaths(list)));
    return computed(() => forge.filesOver(dialog.id) && !disabled());
  }

  function remove(path: string) {
    paths.value = paths.value.filter((p) => p !== path);
  }

  /** The names the release gets, the checksum file last. */
  const names = computed(() => [...(check.value?.files.map((f) => f.name) ?? []), ...(checksums.value ? [CHECKSUMS] : [])]);
  /** Those it has already: attaching replaces them. */
  const replaces = computed(() => names.value.filter((n) => existing().includes(n)));
  /** Two picked files with the same name. */
  const twice = computed(() => names.value.filter((n, i) => names.value.indexOf(n) !== i));
  /** Reasons the files may not be built from the tag. */
  const warnings = computed(() => {
    const c = check.value;
    if (!c) return [];
    const lines: string[] = [];
    if (!c.headIsTag) lines.push(t("dialogs.attachFiles.notOnTag", { tag: tag.value }));
    if (c.dirty) lines.push(t("dialogs.attachFiles.dirty"));
    const older = c.files.filter((f) => f.older).map((f) => f.name);
    if (older.length) lines.push(t("dialogs.attachFiles.older", { files: older.join(", "), tag: tag.value }, older.length));
    return lines;
  });
  const ready = computed(() => !!check.value && !checking.value && paths.value.length > 0 && !twice.value.length);

  let unlisten: (() => void) | null = null;
  onBeforeUnmount(() => unlisten?.());

  /** Run `send`, a backend call that uploads these files, showing its progress meanwhile. */
  async function track<T>(send: () => Promise<T>): Promise<T> {
    progress.value = { file: names.value[0] ?? "", index: 0, count: names.value.length, sent: 0, total: 0 };
    try {
      unlisten ??= await forge.onUploadProgress((p) => (progress.value = p));
      return await send();
    } finally {
      progress.value = null;
    }
  }

  /** Send the files to the draft `id` (GitHub); answers the release afterwards. */
  function upload(id: number): Promise<Release> {
    return track(() =>
      forge.attachReleaseFiles({ id, paths: paths.value, replace: replaces.value.length > 0, checksums: checksums.value }),
    );
  }

  function stop() {
    forge.cancelReleaseUpload();
  }

  return reactive({ paths, check, checking, checksums, progress, problem, names, replaces, twice, warnings, ready, add, takeDrops, remove, track, upload, stop });
}

export type FilesForm = ReturnType<typeof createFilesForm>;

const context = dialogContext<FilesForm>("releaseFiles");
export const provideFilesForm = context.provide;
export const useFilesForm = context.use;
