<script setup lang="ts">
// Renders the open dialogs, newest on top. Each dialog gets its request and reads the rest from
// the stores; it closes itself through the dialogs store.
import type { Component } from "vue";
import { computed, watch } from "vue";
import { dialogLeave } from "@/dialogMotion";
import type { DialogKind } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { useRepositoriesVM } from "@/viewmodels/repositories";
import AbsorbDialog from "@/components/dialogs/absorb/AbsorbDialog.vue";
import AddRepoDialog from "@/components/dialogs/addRepo/AddRepoDialog.vue";
import AttachFilesDialog from "@/components/dialogs/attachFiles/AttachFilesDialog.vue";
import BisectDialog from "@/components/dialogs/bisect/BisectDialog.vue";
import BranchDialog from "@/components/dialogs/branch/BranchDialog.vue";
import ChangeHistoryDialog from "@/components/dialogs/changeHistory/ChangeHistoryDialog.vue";
import CheckStackDialog from "@/components/dialogs/checkStack/CheckStackDialog.vue";
import CleanupDialog from "@/components/dialogs/cleanup/CleanupDialog.vue";
import CloneDialog from "@/components/dialogs/clone/CloneDialog.vue";
import CommitCheckDialog from "@/components/dialogs/commitCheck/CommitCheckDialog.vue";
import CommitTargetDialog from "@/components/dialogs/commitTarget/CommitTargetDialog.vue";
import CompleteCloneDialog from "@/components/dialogs/completeClone/CompleteCloneDialog.vue";
import ConfirmDialog from "@/components/dialogs/confirm/ConfirmDialog.vue";
import CreatePrDialog from "@/components/dialogs/createPr/CreatePrDialog.vue";
import DiscardDialog from "@/components/dialogs/discard/DiscardDialog.vue";
import EditReleaseDialog from "@/components/dialogs/editRelease/EditReleaseDialog.vue";
import FeedbackDialog from "@/components/dialogs/feedback/FeedbackDialog.vue";
import HealthDialog from "@/components/dialogs/health/HealthDialog.vue";
import MergeDialog from "@/components/dialogs/merge/MergeDialog.vue";
import NewRepoDialog from "@/components/dialogs/newRepo/NewRepoDialog.vue";
import NewWorkflowDialog from "@/components/dialogs/newWorkflow/NewWorkflowDialog.vue";
import ParentDialog from "@/components/dialogs/parent/ParentDialog.vue";
import PatchesDialog from "@/components/dialogs/patches/PatchesDialog.vue";
import PublishDialog from "@/components/dialogs/publish/PublishDialog.vue";
import PushDialog from "@/components/dialogs/push/PushDialog.vue";
import RadarDialog from "@/components/dialogs/radar/RadarDialog.vue";
import RecordingsDialog from "@/components/dialogs/recordings/RecordingsDialog.vue";
import RedateDialog from "@/components/dialogs/redate/RedateDialog.vue";
import ReleaseDialog from "@/components/dialogs/release/ReleaseDialog.vue";
import ReshapeDialog from "@/components/dialogs/reshape/ReshapeDialog.vue";
import ResplitDialog from "@/components/dialogs/resplit/ResplitDialog.vue";
import ReviewSheet from "@/components/dialogs/review/ReviewSheet.vue";
import RunCommandDialog from "@/components/dialogs/runCommand/RunCommandDialog.vue";
import RunPipelineDialog from "@/components/dialogs/runPipeline/RunPipelineDialog.vue";
import ScheduleDialog from "@/components/dialogs/schedule/ScheduleDialog.vue";
import SetupDialog from "@/components/dialogs/setup/SetupDialog.vue";
import StackRequestsDialog from "@/components/dialogs/stackRequests/StackRequestsDialog.vue";
import StashDialog from "@/components/dialogs/stash/StashDialog.vue";
import SyncDialog from "@/components/dialogs/sync/SyncDialog.vue";
import SyncStackDialog from "@/components/dialogs/syncStack/SyncStackDialog.vue";
import TagDialog from "@/components/dialogs/tag/TagDialog.vue";
import TimelineDialog from "@/components/dialogs/timeline/TimelineDialog.vue";
import WorktreeDialog from "@/components/dialogs/worktree/WorktreeDialog.vue";
import { useBranchesVM } from "@/viewmodels/branches";

const dialogs = useDialogsStore();
const branches = useBranchesVM();
const repos = useRepositoriesVM();

const components: Record<DialogKind, Component> = {
  absorb: AbsorbDialog,
  addRepo: AddRepoDialog,
  attachFiles: AttachFilesDialog,
  editRelease: EditReleaseDialog,
  bisect: BisectDialog,
  branch: BranchDialog,
  changeHistory: ChangeHistoryDialog,
  checkStack: CheckStackDialog,
  cleanup: CleanupDialog,
  clone: CloneDialog,
  completeClone: CompleteCloneDialog,
  commitCheck: CommitCheckDialog,
  commitTarget: CommitTargetDialog,
  confirm: ConfirmDialog,
  createPr: CreatePrDialog,
  discard: DiscardDialog,
  feedback: FeedbackDialog,
  health: HealthDialog,
  merge: MergeDialog,
  newRepo: NewRepoDialog,
  newWorkflow: NewWorkflowDialog,
  parent: ParentDialog,
  patches: PatchesDialog,
  publish: PublishDialog,
  push: PushDialog,
  radar: RadarDialog,
  recordings: RecordingsDialog,
  redate: RedateDialog,
  release: ReleaseDialog,
  reshape: ReshapeDialog,
  resplit: ResplitDialog,
  review: ReviewSheet,
  runCommand: RunCommandDialog,
  runPipeline: RunPipelineDialog,
  schedule: ScheduleDialog,
  setup: SetupDialog,
  stackRequests: StackRequestsDialog,
  stash: StashDialog,
  sync: SyncDialog,
  syncStack: SyncStackDialog,
  tag: TagDialog,
  timeline: TimelineDialog,
  worktree: WorktreeDialog,
};

/** Dialogs that also work without an open repository; the others wait for its branches. */
const standalone = new Set<DialogKind>(["addRepo", "newRepo", "clone", "confirm", "feedback", "setup"]);
const ready = (kind: DialogKind) => standalone.has(kind) || (!!repos.current && !!branches.branchInfo);
const shown = computed(() => dialogs.stack.filter((r) => ready(r.kind)));

// Dialogs belong to the repository they were opened in. Questions are answered "no".
watch(
  () => repos.current?.path,
  () => {
    for (const r of dialogs.stack) if (r.kind === "confirm") r.resolve(false);
    dialogs.stack = [];
  },
);
</script>

<template>
  <!-- A closed dialog stays in view while it fades out. -->
  <TransitionGroup :css="false" @leave="dialogLeave">
    <component :is="components[r.kind]" v-for="r in shown" :key="r.id" :request="r" />
  </TransitionGroup>
</template>
