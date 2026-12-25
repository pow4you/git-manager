import { computed, reactive, ref, watch } from "vue";
import type { ReleaseDraft } from "@/gateway/forge";
import { errorText } from "@/format";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { useForgeVM } from "@/viewmodels/forge";
import { useNoticesStore } from "@/stores/notices";
import { useRepositoriesVM } from "@/viewmodels/repositories";
import { useTagsVM } from "@/viewmodels/tags";
import { STOPPED } from "@/progress";
import { createFilesForm, provideFilesForm } from "../attachFiles/files";
import { dialogContext } from "../shared/dialogContext";
import { typedText } from "../shared/typedText";
import { newest } from "@/newest";

/** New release: a tag, notes drafted from the commits since the tag before it, and saving it as a
 * draft (GitHub) or publishing it after asking (GitLab, which has no drafts). Files picked here
 * are attached to the draft once it is saved (GitHub), or sent before the release is made, which
 * then links them (GitLab). */
function create(request: DialogRequest<"release">) {
  const dialogs = useDialogsStore();
  const forge = useForgeVM();
  const close = () => dialogs.close(request);

  const released = new Set((forge.status?.releases ?? []).map((r) => r.tag));
  /** Local tags, newest version first; those without a release come first. */
  const tags = (useTagsVM().rows ?? []).filter((r) => !!r.hash).map((r) => r.name);
  const choices = [...tags.filter((x) => !released.has(x)), ...tags.filter((x) => released.has(x))];
  const kept = typedText<{ tag: string; name: string | null; notes: string | null }>("release", useRepositoriesVM().current?.path ?? "", request.tag);
  /** Opened without a tag, the text comes back with the tag it was written for. */
  const keptTag = !request.tag && kept.saved && tags.includes(kept.saved.tag) && !released.has(kept.saved.tag) ? kept.saved.tag : null;
  const tag = ref(request.tag ?? keptTag ?? choices[0] ?? "");

  const draft = ref<ReleaseDraft | null>(null);
  const name = ref(kept.saved?.name ?? "");
  const notes = ref(kept.saved?.notes ?? "");
  const prerelease = ref(false);
  /** The notes were edited: another tag keeps them. */
  const touched = ref(!!kept.saved?.notes);
  /** The title was edited: another tag keeps it. */
  const named = ref(!!kept.saved?.name);
  kept.follow(() => {
    const typed = { tag: tag.value, name: (named.value && name.value) || null, notes: (touched.value && notes.value) || null };
    return typed.name || typed.notes ? typed : null;
  });
  const loading = ref(false);
  const busy = ref(false);
  const error = ref<string | null>(null);
  /** Files to attach once the draft is saved (GitHub). A new release has none yet. */
  const files = provideFilesForm(createFilesForm(request, tag, () => []));
  /** The draft was saved but its files failed: saving again would make a second one. */
  const saved = ref(false);

  /** The tag as title and the notes worked out from the commits, where nothing was typed. */
  function fill() {
    if (!touched.value) notes.value = draft.value?.notes ?? "";
    if (!named.value) name.value = tag.value;
  }
  function startOver() {
    kept.restored.value = false;
    touched.value = false;
    named.value = false;
    fill();
  }

  const token = newest();
  watch(
    tag,
    async (tg) => {
      const mine = token.begin();
      if (!tg) return;
      loading.value = true;
      error.value = null;
      try {
        const d = await forge.releaseDraft(tg);
        if (!mine()) return;
        draft.value = d;
        fill();
      } catch (e) {
        if (mine()) error.value = errorText(e);
      } finally {
        if (mine()) loading.value = false;
      }
    },
    { immediate: true },
  );

  const hasRelease = computed(() => released.has(tag.value));
  /** GitHub keeps it as a draft; GitLab publishes on create. */
  const drafts = computed(() => draft.value?.drafts ?? forge.status?.repo?.kind !== "gitlab");
  const filesOk = computed(() => !files.paths.length || files.ready);
  const canCreate = computed(
    () => !busy.value && !loading.value && !!draft.value && !!tag.value && !hasRelease.value && filesOk.value && !saved.value,
  );

  async function submit() {
    if (!draft.value) return;
    const publish = !drafts.value;
    if (publish) {
      const ok = await dialogs.confirm({
        title: t("dialogs.release.publishTitle", { name: name.value || tag.value }),
        message: t("dialogs.release.publishMessage", { forge: forge.words.forge }),
        confirmLabel: t("dialogs.release.publish"),
      });
      if (!ok) return;
    }
    busy.value = true;
    error.value = null;
    try {
      const fields = { tag: tag.value, name: name.value, notes: notes.value, prerelease: prerelease.value, publish };
      const r =
        publish && files.paths.length
          ? await files.track(() => forge.createRelease({ ...fields, files: files.paths, checksums: files.checksums }))
          : await forge.createRelease(fields);
      kept.used();
      if (r.draft && files.paths.length) {
        try {
          await files.upload(r.id);
        } catch (e) {
          // The draft is saved; only the files are missing. Its menu can attach them again.
          const text = errorText(e);
          error.value = t("dialogs.release.filesFailed", { error: text === STOPPED ? t("dialogs.attachFiles.stopped") : text });
          void forge.load();
          saved.value = true;
          return;
        }
      }
      close();
      useNoticesStore().say(t(r.draft ? "forge.savedDraft" : "forge.published", { name: r.name }), { url: r.url });
      await forge.load();
    } catch (e) {
      const text = errorText(e);
      error.value = text === STOPPED ? t("dialogs.release.stoppedBefore") : text;
    } finally {
      busy.value = false;
    }
  }

  return reactive({
    choices,
    tag,
    draft,
    name,
    notes,
    prerelease,
    touched,
    named,
    restored: kept.restored,
    startOver,
    loading,
    busy,
    error,
    hasRelease,
    drafts,
    files,
    canCreate,
    close,
    submit,
  });
}

const context = dialogContext<ReturnType<typeof create>>("release");
export const provideRelease = (request: DialogRequest<"release">) => context.provide(create(request));
export const useRelease = context.use;
