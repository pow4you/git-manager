import { computed, onMounted, reactive } from "vue";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { useForgeVM } from "@/viewmodels/forge";
import { dialogContext } from "../shared/dialogContext";
import { useOutgoing } from "../shared/outgoing";

/** Push: where the branch goes and what goes out. With `force` it replaces its upstream. */
function create(request: DialogRequest<"push">) {
  const { branch } = request;
  const force = !!request.force;
  const outgoing = useOutgoing(branch, force);
  onMounted(outgoing.load);

  const receipt = computed(() => outgoing.receipt);
  const place = computed(() => (receipt.value ? `${receipt.value.remote}/${receipt.value.remoteBranch}` : ""));
  const title = computed(() => t(force ? "dialogs.push.titleForce" : "dialogs.push.title", { branch }));
  /** The remote has commits this branch lacks, so it refuses a plain push. */
  const refused = computed(() => !force && !!receipt.value?.theirsTotal);
  const nothing = computed(() => {
    const r = receipt.value;
    return !!r && !r.newBranch && !r.total && !(force && r.theirsTotal);
  });
  const summary = computed(() => {
    const r = receipt.value;
    if (!r) return "";
    if (nothing.value) return t("dialogs.push.nothing", { place: place.value });
    if (r.newBranch) return r.total ? t("dialogs.push.newBranch", { place: place.value }, r.total) : t("dialogs.push.newName", { place: place.value });
    return t("dialogs.push.commits", { place: place.value }, r.total);
  });
  const command = computed(() => {
    const r = receipt.value;
    if (!r) return "";
    return force
      ? `git push --force-with-lease=${r.remoteBranch}:${r.lease?.slice(0, 7) ?? ""} ${r.remote} ${branch}:${r.remoteBranch}`
      : `git push --set-upstream ${r.remote} ${branch}`;
  });

  const ready = computed(() => !outgoing.loading && !!receipt.value && !nothing.value && !refused.value);
  /** Something is off that the person can still decide to send. */
  const anyway = computed(() => outgoing.findings.length > 0);

  const close = () => useDialogsStore().close(request);
  function push() {
    if (!ready.value) return;
    close();
    useForgeVM().pushNow(branch, force ? receipt.value?.lease : null);
  }

  return reactive({ branch, force, outgoing, receipt, place, title, refused, nothing, summary, command, ready, anyway, close, push });
}

const context = dialogContext<ReturnType<typeof create>>("push");
export const providePush = (request: DialogRequest<"push">) => context.provide(create(request));
