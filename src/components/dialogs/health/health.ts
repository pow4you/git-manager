import { computed, onMounted, reactive, ref } from "vue";
import { formatSize } from "@/cloneOptions";
import { errorText } from "@/format";
import type { Health, Maintained } from "@/gateway/repositories";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { useRepositoriesVM } from "@/viewmodels/repositories";
import { useSyncVM } from "@/viewmodels/sync";
import { dialogContext, dialogTask } from "../shared/dialogContext";

const count = (n: number) => n.toLocaleString();

/** Repository health: size, shape and upkeep, and `git maintenance` now or on a schedule. */
function create(request: DialogRequest<"health">) {
  const dialogs = useDialogsStore();
  const repos = useRepositoriesVM();
  const { busy, error, run } = dialogTask();
  const health = ref<Health | null>(null);
  const done = ref<Maintained | null>(null);

  async function load() {
    health.value = await repos.health();
  }
  onMounted(() => load().catch((e) => (error.value = errorText(e))));

  /** Label and value pairs: what there is. */
  const shape = computed<[string, string][]>(() => {
    const h = health.value;
    if (!h) return [];
    return [
      [t("dialogs.health.size"), formatSize(h.size)],
      [t("dialogs.health.objects"), t("dialogs.health.objectsValue", { loose: count(h.loose), packs: count(h.packs) })],
      [
        t("dialogs.health.refs"),
        t("dialogs.health.refsValue", { branches: count(h.branches), remote: count(h.remoteBranches), tags: count(h.tags) }),
      ],
      [t("dialogs.health.files"), count(h.files)],
    ];
  });

  const yes = (on: boolean) => t(on ? "dialogs.health.on" : "dialogs.health.off");

  /** Label and value pairs: what makes it fast, or leaves something out. */
  const upkeep = computed<[string, string][]>(() => {
    const h = health.value;
    if (!h) return [];
    const { filter, shallowSince, folders } = h.clone;
    const out: [string, string][] = [
      [t("dialogs.health.commitGraph"), t(h.commitGraph ? "dialogs.health.there" : "dialogs.health.missing")],
      [t("dialogs.health.fsmonitor"), yes(h.fsmonitor)],
      [t("dialogs.health.watching"), t(useSyncVM().filesWatched ? "dialogs.health.watched" : "dialogs.health.onFocus")],
      [t("dialogs.health.schedule"), yes(h.scheduled)],
    ];
    if (filter) out.push([t("dialogs.health.partial"), filter]);
    if (shallowSince) out.push([t("dialogs.health.shallow"), shallowSince]);
    if (folders) out.push([t("dialogs.health.sparse"), folders.join(", ") || t("sidebar.thisClone.topOnly")]);
    return out;
  });

  const largest = computed(() => {
    const h = health.value;
    if (!h) return [];
    return [
      { title: t("dialogs.health.largestFolders"), items: h.largestFolders },
      { title: t("dialogs.health.largestFiles"), items: h.largestFiles },
    ].filter((l) => l.items.length);
  });

  /** Each read with its time before and after maintenance. */
  const timings = computed(() =>
    (done.value?.after ?? []).map((a) => ({
      name: t(`dialogs.health.read.${a.read}`),
      before: done.value?.before.find((b) => b.read === a.read)?.ms,
      after: a.ms,
    })),
  );

  const maintain = () =>
    run(async () => {
      done.value = await repos.maintain();
      await load();
    });

  const schedule = (on: boolean) =>
    run(async () => {
      await repos.scheduleMaintenance(on);
      await load();
    });

  const close = () => {
    if (!busy.value) dialogs.close(request);
  };

  return reactive({ busy, error, health, shape, upkeep, largest, timings, maintain, schedule, close });
}

const context = dialogContext<ReturnType<typeof create>>("health");
export const provideHealth = (request: DialogRequest<"health">) => context.provide(create(request));
