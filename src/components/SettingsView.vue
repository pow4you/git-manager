<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import type { AboutInfo, BranchInfo, BranchLayout, Ide, IdeChoice, Identity, LayoutKind, Period, RepoBranching, Settings } from "../api";
import { api, errorText } from "../api";
import { branchingFor, periodName, preset, resolveRoles, withBranching, withPeriod } from "../layout";
import ProfilesPanel from "./ProfilesPanel.vue";

export type SettingsSection = "general" | "branches" | "ide" | "accounts" | "about";

const props = defineProps<{
  repo: string;
  repoName: string;
  settings: Settings;
  identity: Identity | null;
  branchInfo: BranchInfo | null;
  section: SettingsSection;
  /** Closing was tried with unsaved edits. */
  blocked: boolean;
}>();
const emit = defineEmits<{
  save: [settings: Settings];
  section: [section: SettingsSection];
  identity: [identity: Identity];
  dirty: [dirty: boolean];
  leave: [];
  stay: [];
}>();

const THEMES: { id: Settings["theme"]; label: string }[] = [
  { id: "system", label: "System" },
  { id: "light", label: "Light" },
  { id: "dark", label: "Dark" },
];

const SECTIONS: { id: SettingsSection; label: string }[] = [
  { id: "general", label: "General" },
  { id: "branches", label: "Branches" },
  { id: "ide", label: "IDE" },
  { id: "accounts", label: "Accounts" },
  { id: "about", label: "About" },
];

const ides = ref<Ide[]>([]);
const scanning = ref(false);
const about = ref<AboutInfo | null>(null);
const message = ref<{ text: string; error: boolean } | null>(null);
const testing = ref(false);
watch(
  () => props.section,
  () => (message.value = null),
);

async function scan(rescan: boolean) {
  scanning.value = true;
  try {
    ides.value = await api.detectIdes(rescan);
  } catch (e) {
    message.value = { text: errorText(e), error: true };
  } finally {
    scanning.value = false;
  }
}

onMounted(async () => {
  void scan(false);
  try {
    about.value = await api.aboutInfo();
  } catch {
    /* About is informational only. */
  }
});

// ----- General -----

function update(patch: Partial<Settings>) {
  emit("save", { ...patched(), ...patch });
}

// ----- Text fields: edited as drafts, saved on Enter or when the field loses focus -----

type Drafts = {
  staleDays: number;
  globalName: string;
  globalCommand: string;
  repoName: string;
  repoCommand: string;
  pattern: string;
  words: number;
  testing: string;
  production: string;
  sprintDays: number;
  sprintStart: string;
};

function savedValues(s: Settings): Drafts {
  const own = s.repoIde[repoKeyIn(s)];
  const b = branchingFor(s, props.repo);
  return {
    pattern: b.pattern,
    words: b.words || 4,
    testing: b.layout.testing,
    production: b.layout.production,
    sprintDays: b.layout.sprintDays,
    sprintStart: b.layout.sprintStart,
    staleDays: s.staleDays,
    globalName: s.ide?.id === "custom" ? s.ide.name : "",
    globalCommand: s.ide?.id === "custom" ? s.ide.command ?? "" : "",
    repoName: own?.id === "custom" ? own.name : "",
    repoCommand: own?.id === "custom" ? own.command ?? "" : "",
  };
}

const drafts = ref<Drafts>(savedValues(props.settings));
// After a save, refresh only the drafts that were not being edited.
watch(
  () => props.settings,
  (now, old) => {
    const before = savedValues(old);
    const after = savedValues(now);
    const d = { ...drafts.value };
    for (const k of Object.keys(d) as (keyof Drafts)[]) if (d[k] === before[k]) (d as Record<string, unknown>)[k] = after[k];
    drafts.value = d;
  },
);

const validDays = (d: number) => Number.isFinite(d) && Math.round(d) >= 1 && Math.round(d) <= 3650;
const validPattern = (p: string) => !p.trim() || (p.includes("{name}") && !/\s/.test(p.trim()));
const validWords = (w: number) => Number.isFinite(w) && Math.round(w) >= 1 && Math.round(w) <= 8;
/** 4 words is the default, stored as 0 so a later default change reaches it. */
const storedWords = (w: number) => (Math.round(w) === 4 ? 0 : Math.round(w));
const validSprintDays = (d: number) => Number.isFinite(d) && Math.round(d) >= 0 && Math.round(d) <= 90;

const dirtyFields = computed(() => {
  const saved = savedValues(props.settings);
  return (Object.keys(saved) as (keyof Drafts)[]).filter((k) => drafts.value[k] !== saved[k]);
});
const profilesDirty = ref(false);
const dirtyWhere = computed(() => {
  const out: string[] = [];
  if (dirtyFields.value.includes("staleDays")) out.push("General: stale remote branches");
  if (dirtyFields.value.some((k) => k.startsWith("global"))) out.push("IDE: default custom command");
  if (dirtyFields.value.some((k) => k.startsWith("repo"))) out.push(`IDE: custom command for ${props.repoName}`);
  if (dirtyFields.value.some((k) => k === "pattern" || k === "words")) out.push(`Branches: names for ${props.repoName}`);
  if (dirtyFields.value.some((k) => ["testing", "production", "sprintDays", "sprintStart"].includes(k)))
    out.push(`Branches: layout of ${props.repoName}`);
  if (profilesDirty.value) out.push("Accounts: profile being edited");
  return out;
});
watch(
  () => dirtyWhere.value.length > 0,
  (d) => emit("dirty", d),
);

/** Saved settings with every valid draft applied. */
function patched(): Settings {
  const s = props.settings;
  const d = drafts.value;
  const next: Settings = { ...s, repoIde: { ...s.repoIde } };
  if (validDays(d.staleDays)) next.staleDays = Math.round(d.staleDays);
  if (s.ide?.id === "custom")
    next.ide = { ...s.ide, name: d.globalName.trim() || "custom command", command: d.globalCommand };
  const own = s.repoIde[repoKey.value];
  if (own?.id === "custom")
    next.repoIde[repoKey.value] = { ...own, name: d.repoName.trim() || "custom command", command: d.repoCommand };
  const b = branchingFor(s, props.repo);
  const layout: BranchLayout = {
    ...b.layout,
    testing: d.testing.trim(),
    production: d.production.trim(),
    sprintDays: validSprintDays(d.sprintDays) ? Math.round(d.sprintDays) : b.layout.sprintDays,
    sprintStart: d.sprintStart,
  };
  const nb: RepoBranching = {
    ...b,
    pattern: validPattern(d.pattern) ? d.pattern.trim() : b.pattern,
    words: validWords(d.words) ? storedWords(d.words) : b.words,
    layout,
  };
  return JSON.stringify(nb) === JSON.stringify(b) ? next : withBranching(next, props.repo, nb);
}

function commitDrafts() {
  const d = drafts.value;
  const saved = savedValues(props.settings);
  if (!validDays(d.staleDays)) drafts.value = { ...drafts.value, staleDays: props.settings.staleDays };
  if (!validWords(d.words)) drafts.value = { ...drafts.value, words: saved.words };
  if (!validSprintDays(d.sprintDays)) drafts.value = { ...drafts.value, sprintDays: saved.sprintDays };
  // An invalid pattern stays as typed, with its hint, until it is fixed.
  if (dirtyFields.value.length) emit("save", patched());
}

const profilesPanel = ref<InstanceType<typeof ProfilesPanel> | null>(null);

async function saveAndLeave() {
  commitDrafts();
  if (profilesPanel.value && !(await profilesPanel.value.save())) {
    emit("section", "accounts");
    return;
  }
  emit("leave");
}

function discardAndLeave() {
  drafts.value = savedValues(props.settings);
  profilesPanel.value?.discard();
  emit("leave");
}

// ----- IDE -----

/** Option value for a choice: a detected IDE id, `custom`, or `` for the fallback. */
const valueOf = (c: IdeChoice | null | undefined) => c?.id ?? "";

function choiceFor(value: string, command: string | null): IdeChoice | null {
  if (!value) return null;
  if (value === "custom") return { id: "custom", name: "custom command", path: null, command: command ?? "" };
  const ide = ides.value.find((i) => i.id === value);
  return ide ? { id: ide.id, name: ide.name, path: ide.path, command: null } : null;
}

function repoKeyIn(s: Settings) {
  return Object.keys(s.repoIde).find((k) => k.toLowerCase() === props.repo.toLowerCase()) ?? props.repo;
}
const repoKey = computed(() => repoKeyIn(props.settings));
const repoChoice = computed(() => props.settings.repoIde[repoKey.value] ?? null);

const fallbackName = computed(() => {
  const ws = ides.value.find((i) => i.id === "webstorm") ?? ides.value[0];
  return ws ? ws.name : "none found";
});

function setGlobal(value: string) {
  update({ ide: choiceFor(value, props.settings.ide?.command ?? null) });
}


function setRepo(value: string) {
  const map = { ...patched().repoIde };
  const c = choiceFor(value, repoChoice.value?.command ?? null);
  if (c) map[repoKey.value] = c;
  else delete map[repoKey.value];
  update({ repoIde: map });
}



/** The choice that applies to this repo right now (what "Open in ..." uses). */
const effective = computed<IdeChoice | null>(
  () => repoChoice.value ?? props.settings.ide ?? choiceFor(ides.value.find((i) => i.id === "webstorm")?.id ?? ides.value[0]?.id ?? "", null),
);

async function test() {
  const c = effective.value;
  if (!c) return;
  testing.value = true;
  message.value = null;
  try {
    await api.testIde(props.repo, c);
    message.value = { text: `Opened ${props.repoName} in ${c.name}.`, error: false };
  } catch (e) {
    message.value = { text: errorText(e), error: true };
  } finally {
    testing.value = false;
  }
}

const missing = (c: IdeChoice | null) => !!c && c.id !== "custom" && !ides.value.some((i) => i.path === c.path);

// ----- Branches -----

const branching = computed(() => branchingFor(props.settings, props.repo));
const localBranches = computed(() => props.branchInfo?.branches.filter((b) => b.kind === "local").map((b) => b.branch) ?? []);

function saveBranching(patch: Partial<RepoBranching>) {
  emit("save", withBranching(patched(), props.repo, { ...branchingFor(patched(), props.repo), ...patch }));
}

function saveLayout(patch: Partial<BranchLayout>) {
  const b = branchingFor(patched(), props.repo);
  saveBranching({ layout: { ...b.layout, ...patch } });
}

function chooseKind(kind: LayoutKind) {
  const b = branchingFor(patched(), props.repo);
  saveBranching({ layout: preset(kind, b.layout) });
}

const SOURCES: Record<string, string> = {
  setting: "chosen here",
  "origin/HEAD": "from origin/HEAD",
  github: "GitHub's default branch",
  "init.defaultBranch": "from git config init.defaultBranch",
  name: "a local branch with a usual name (main, master, trunk, develop)",
};

const defaultNote = computed(() => {
  const i = props.branchInfo;
  if (!i) return "";
  if (!i.defaultBranch) return "No default branch found; choose one.";
  return `Now: ${i.defaultBranch}, ${SOURCES[i.defaultSource] ?? i.defaultSource}. Used for merged badges, Clean up, resplit and as the integration branch.`;
});

const EXAMPLES = ["Add highlightMatch to search.ts", "Fix the footer on small screens", "Update vue to 3.5.13"];
const previewNames = ref<string[]>([]);
let previewTimer: ReturnType<typeof setTimeout> | undefined;
watch(
  () => [drafts.value.pattern, drafts.value.words] as const,
  ([pattern, words]) => {
    clearTimeout(previewTimer);
    if (!validPattern(pattern) || !validWords(words)) return;
    previewTimer = setTimeout(async () => {
      previewNames.value = await api.branchNamePreview(pattern, Math.round(words), EXAMPLES).catch(() => []);
    }, 150);
  },
  { immediate: true },
);

const roles = computed(() => (props.branchInfo ? resolveRoles(branching.value, props.branchInfo) : null));
const protectedList = computed(() => [...(roles.value?.protected ?? [])].join(", "));

const LAYOUT_HINTS: Record<LayoutKind, string> = {
  "": "Without a layout nothing is protected and the sidebar shows one list of local branches.",
  simple: "Feature branches start from the integration branch and merge back into it.",
  environments: "Feature branches merge into the integration branch; Promote merges it into testing, and testing into production, each with a merge commit.",
  timeboxed: "Each period gets a work branch cut from the integration branch. Feature branches start from it and merge back; when the period is over, Close merges it into the integration branch.",
  custom: "The same fields, all editable. Leave a branch empty for none.",
};

/** Today's branch name for each period, as option labels. */
const periodExamples = computed(() => {
  const l = branching.value.layout;
  const today = new Date();
  return { day: periodName("day", l, today), week: periodName("week", l, today), sprint: periodName("sprint", l, today) };
});

function setPeriod(p: Period) {
  const b = branchingFor(patched(), props.repo);
  saveBranching({ layout: withPeriod(b.layout, p) });
}
</script>

<template>
  <div class="settings">
    <nav class="sections">
      <button
        v-for="s in SECTIONS"
        :key="s.id"
        :class="{ active: section === s.id }"
        @click="emit('section', s.id)"
      >
        {{ s.label }}
      </button>
    </nav>

    <div class="content">
      <div v-if="blocked && dirtyWhere.length" class="unsaved" role="alert">
        <div>
          <strong>Unsaved changes</strong>
          <ul>
            <li v-for="w in dirtyWhere" :key="w">{{ w }}</li>
          </ul>
        </div>
        <div class="unsaved-actions">
          <button class="primary" @click="saveAndLeave">Save and close</button>
          <button @click="discardAndLeave">Discard</button>
          <button @click="emit('stay')">Keep editing</button>
        </div>
      </div>
      <p v-if="message" class="message" :class="{ error: message.error }">{{ message.text }}</p>

      <section v-show="section === 'general'">
        <h2>General</h2>
        <div class="row">
          <span class="label">Theme</span>
          <span class="segmented" role="radiogroup" aria-label="Theme">
            <button
              v-for="t in THEMES"
              :key="t.id"
              role="radio"
              :aria-checked="settings.theme === t.id"
              :class="{ on: settings.theme === t.id }"
              @click="update({ theme: t.id })"
            >
              {{ t.label }}
            </button>
          </span>
        </div>
        <label class="row">
          <span class="label">Stale remote branches</span>
          <span>
            no commits for
            <input
              v-model.number="drafts.staleDays"
              class="num"
              type="number"
              min="1"
              max="3650"
              @change="commitDrafts"
              @keydown.enter="commitDrafts"
            />
            days
          </span>
          <span class="hint muted">Marks branches as stale in the sidebar and preselects them in Clean up.</span>
        </label>
        <label class="row check">
          <input
            type="checkbox"
            :checked="settings.refreshOnFocus"
            @change="update({ refreshOnFocus: ($event.target as HTMLInputElement).checked })"
          />
          <span>Reload branches, history and changes when the window gets focus</span>
        </label>
        <label class="row check">
          <input
            type="checkbox"
            :checked="settings.githubOnFocus"
            :disabled="!settings.refreshOnFocus"
            @change="update({ githubOnFocus: ($event.target as HTMLInputElement).checked })"
          />
          <span>Also reload pull requests and checks (at most every two minutes)</span>
        </label>
      </section>

      <section v-show="section === 'branches'">
        <h2>Branches</h2>
        <p class="muted">For {{ repoName }}.</p>
        <label class="row">
          <span class="label">Default branch</span>
          <select :value="branching.defaultBranch" @change="saveBranching({ defaultBranch: ($event.target as HTMLSelectElement).value })">
            <option value="">Detect</option>
            <option v-for="b in localBranches" :key="b" :value="b">{{ b }}</option>
          </select>
          <span class="hint muted">{{ defaultNote }}</span>
        </label>

        <h3>Names for new branches</h3>
        <label class="row">
          <span class="label">Pattern</span>
          <input
            v-model="drafts.pattern"
            class="mono"
            placeholder="{type}/{name}"
            spellcheck="false"
            @change="commitDrafts"
            @keydown.enter="commitDrafts"
          />
          <span v-if="!validPattern(drafts.pattern)" class="hint error">The pattern needs {name} and no spaces.</span>
          <span v-else class="hint muted">
            {type} becomes feat, fix, docs, test, refactor or chore, read from the commit message; {name} is the message
            without its verb. A prefix such as lea/{name} works too; leave out {type} to drop it.
          </span>
        </label>
        <label class="row">
          <span class="label">Words in {name}</span>
          <span>
            at most
            <input
              v-model.number="drafts.words"
              class="num"
              type="number"
              min="1"
              max="8"
              @change="commitDrafts"
              @keydown.enter="commitDrafts"
            />
            words
          </span>
        </label>
        <div class="row">
          <span class="label">Examples</span>
          <ul class="examples">
            <li v-for="(n, i) in previewNames" :key="i">
              <span class="muted">{{ EXAMPLES[i] }}</span> <span class="mono">{{ n }}</span>
            </li>
          </ul>
        </div>
        <p class="muted small">Used by Commit to new branch, the resplit board, its suggestions and New branch from a commit.</p>

        <h3>Layout</h3>
        <label class="row">
          <span class="label">Layout</span>
          <select :value="branching.layout.kind" @change="chooseKind(($event.target as HTMLSelectElement).value as LayoutKind)">
            <option value="">None</option>
            <option value="simple">Simple: main plus feature branches</option>
            <option value="environments">Environments: main, testing, production</option>
            <option value="timeboxed">Time-boxed: day, week or sprint branches</option>
            <option value="custom">Custom</option>
          </select>
          <span class="hint muted">{{ LAYOUT_HINTS[branching.layout.kind] }}</span>
        </label>
        <template v-if="branching.layout.kind">
          <label class="row">
            <span class="label">Integration</span>
            <select :value="branching.layout.integration" @change="saveLayout({ integration: ($event.target as HTMLSelectElement).value })">
              <option value="">The default branch{{ branchInfo?.defaultBranch ? ` (${branchInfo.defaultBranch})` : "" }}</option>
              <option v-for="b in localBranches" :key="b" :value="b">{{ b }}</option>
            </select>
          </label>
          <template v-if="branching.layout.kind === 'environments' || branching.layout.kind === 'custom'">
            <label class="row">
              <span class="label">Testing</span>
              <input
                v-model="drafts.testing"
                class="mono"
                spellcheck="false"
                :placeholder="branching.layout.kind === 'environments' ? 'testing' : 'none'"
                @change="commitDrafts"
                @keydown.enter="commitDrafts"
              />
            </label>
            <label class="row">
              <span class="label">Production</span>
              <input
                v-model="drafts.production"
                class="mono"
                spellcheck="false"
                :placeholder="branching.layout.kind === 'environments' ? 'deploy/prod' : 'none'"
                @change="commitDrafts"
                @keydown.enter="commitDrafts"
              />
              <span class="hint muted">Promote creates a branch that does not exist yet from the one before it.</span>
            </label>
          </template>
          <template v-if="branching.layout.kind === 'timeboxed' || branching.layout.kind === 'custom'">
            <label class="row">
              <span class="label">Period</span>
              <select
                :value="branching.layout.period || (branching.layout.kind === 'timeboxed' ? 'day' : '')"
                @change="setPeriod(($event.target as HTMLSelectElement).value as Period)"
              >
                <option v-if="branching.layout.kind === 'custom'" value="">None</option>
                <option value="day">Day: {{ periodExamples.day }}</option>
                <option value="week">Week: {{ periodExamples.week }}</option>
                <option value="sprint">Sprint: {{ periodExamples.sprint }}</option>
              </select>
              <span v-if="roles?.currentPeriod" class="hint muted">This period: {{ roles.currentPeriod }}.</span>
            </label>
            <template v-if="branching.layout.period === 'sprint'">
              <label class="row">
                <span class="label">Sprint length</span>
                <span>
                  <input
                    v-model.number="drafts.sprintDays"
                    class="num"
                    type="number"
                    min="1"
                    max="90"
                    placeholder="14"
                    @change="commitDrafts"
                    @keydown.enter="commitDrafts"
                  />
                  days
                </span>
              </label>
              <label class="row">
                <span class="label">Sprint 1 starts</span>
                <input v-model="drafts.sprintStart" type="date" @change="commitDrafts" />
              </label>
            </template>
          </template>
          <div class="row">
            <span class="label">Protected</span>
            <span class="mono">{{ protectedList || "none" }}</span>
            <span class="hint muted">
              Committing on these offers Commit to new branch first, and local commits on them that the remote does not
              have get a banner to move them to branches.
            </span>
          </div>
        </template>
      </section>

      <section v-show="section === 'ide'">
        <h2>IDE</h2>
        <p class="muted">Files, diffs and conflicts open here. Double-click a line in a diff to open the file at that line.</p>

        <div class="ide-block">
          <h3>Default for all repositories</h3>
          <select :value="valueOf(settings.ide)" @change="setGlobal(($event.target as HTMLSelectElement).value)">
            <option value="">Automatic ({{ fallbackName }})</option>
            <option v-for="i in ides" :key="i.id" :value="i.id">
              {{ i.name }}{{ i.version ? ` ${i.version}` : "" }}
            </option>
            <option value="custom">Custom command...</option>
          </select>
          <p v-if="missing(settings.ide)" class="error small">
            {{ settings.ide?.name }} was not found at {{ settings.ide?.path }} any more. Choose it again.
          </p>
          <template v-if="settings.ide?.id === 'custom'">
            <label class="row">
              <span class="label">Name</span>
              <input v-model="drafts.globalName" @change="commitDrafts" @keydown.enter="commitDrafts" />
            </label>
            <label class="row">
              <span class="label">Command</span>
              <input
                class="mono"
                v-model="drafts.globalCommand"
                placeholder='"C:\Tools\editor.exe" {repo} --goto {file}:{line}'
                spellcheck="false"
                @change="commitDrafts"
                @keydown.enter="commitDrafts"
              />
            </label>
            <p class="hint muted">
              <span class="mono">{repo}</span>, <span class="mono">{file}</span> and <span class="mono">{line}</span>
              are filled in. When only the repo is opened, words with {file} or {line} (and a flag right before them)
              are left out.
            </p>
          </template>
        </div>

        <div class="ide-block">
          <h3>For {{ repoName }}</h3>
          <select :value="valueOf(repoChoice)" @change="setRepo(($event.target as HTMLSelectElement).value)">
            <option value="">Use the default</option>
            <option v-for="i in ides" :key="i.id" :value="i.id">
              {{ i.name }}{{ i.version ? ` ${i.version}` : "" }}
            </option>
            <option value="custom">Custom command...</option>
          </select>
          <p v-if="missing(repoChoice)" class="error small">
            {{ repoChoice?.name }} was not found at {{ repoChoice?.path }} any more. Choose it again.
          </p>
          <template v-if="repoChoice?.id === 'custom'">
            <label class="row">
              <span class="label">Name</span>
              <input v-model="drafts.repoName" @change="commitDrafts" @keydown.enter="commitDrafts" />
            </label>
            <label class="row">
              <span class="label">Command</span>
              <input
                class="mono"
                v-model="drafts.repoCommand"
                spellcheck="false"
                @change="commitDrafts"
                @keydown.enter="commitDrafts"
              />
            </label>
          </template>
        </div>

        <div class="test">
          <button :disabled="testing || !effective" @click="test">
            {{ testing ? "Opening..." : `Test: open ${repoName} in ${effective?.name ?? "..."}` }}
          </button>
          <button :disabled="scanning" title="Look for installed IDEs again" @click="scan(true)">
            {{ scanning ? "Scanning..." : "Scan again" }}
          </button>
        </div>

        <h3>Found on this computer</h3>
        <table class="found">
          <tr v-for="i in ides" :key="i.id">
            <td>{{ i.name }}</td>
            <td class="muted">{{ i.version ?? "" }}</td>
            <td class="mono muted path" :title="i.path">{{ i.path }}</td>
          </tr>
          <tr v-if="!ides.length && !scanning">
            <td class="muted">No supported IDE found. Use a custom command.</td>
          </tr>
        </table>
      </section>

      <section v-show="section === 'accounts'">
        <h2>Accounts</h2>
        <ProfilesPanel
          ref="profilesPanel"
          :repo="repo"
          :repo-name="repoName"
          :identity="identity"
          @changed="emit('identity', $event)"
          @dirty="profilesDirty = $event"
        />
      </section>

      <section v-show="section === 'about'">
        <h2>About</h2>
        <dl v-if="about">
          <dt>Version</dt>
          <dd>{{ about.version }}</dd>
          <dt>git</dt>
          <dd>{{ about.gitVersion }}</dd>
          <dt>Settings and profiles</dt>
          <dd class="mono">{{ about.configDir }}</dd>
          <dt>Undo log</dt>
          <dd><span class="mono">.git/git-manager/</span> in each repository</dd>
        </dl>
      </section>
    </div>
  </div>
</template>

<style scoped>
.settings {
  display: grid;
  grid-template-columns: 10rem minmax(0, 1fr);
  min-height: 0;
}

.sections {
  display: flex;
  flex-direction: column;
  gap: 0.125rem;
  padding: 0.75rem 0.5rem;
  border-right: 0.0625rem solid var(--border);
}

.sections button {
  text-align: left;
  border-color: transparent;
  background: transparent;
}

.sections button.active {
  background: var(--bg-subtle);
  border-color: var(--border);
  font-weight: 600;
}

.content {
  overflow: auto;
  padding: 0.75rem 1.5rem 1.5rem;
  max-width: 47.5rem;
}

h2 {
  margin: 0.25rem 0 0.75rem;
  font-size: 1rem;
}

h3 {
  margin: 1rem 0 0.375rem;
  font-size: 0.8125rem;
}

.row {
  display: grid;
  grid-template-columns: 11.25rem minmax(0, 1fr);
  align-items: center;
  gap: 0.25rem 0.75rem;
  margin: 0.5rem 0;
}

.row .hint {
  grid-column: 2;
}

.row.check {
  display: flex;
  gap: 0.5rem;
}

.label {
  color: var(--text-muted);
}

input:not([type="checkbox"]),
select {
  font: inherit;
  color: inherit;
  background: var(--bg);
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
  padding: 0.25rem 0.5rem;
  user-select: text;
}

select {
  min-width: 16.25rem;
}

.num {
  width: 4.5rem;
  margin: 0 0.25rem;
}

.hint,
.small {
  font-size: 0.75rem;
}

.examples {
  margin: 0;
  padding: 0;
  list-style: none;
  display: grid;
  gap: 0.125rem;
}

.examples li {
  display: flex;
  gap: 0.5rem;
  flex-wrap: wrap;
}

.ide-block {
  padding: 0.25rem 0 0.5rem;
}

.test {
  display: flex;
  gap: 0.5rem;
  margin: 0.75rem 0;
}

.found {
  border-collapse: collapse;
  width: 100%;
}

.found td {
  padding: 0.1875rem 0.75rem 0.1875rem 0;
  vertical-align: top;
}

.path {
  font-size: 0.75rem;
  word-break: break-all;
}

dl {
  display: grid;
  grid-template-columns: max-content 1fr;
  gap: 0.375rem 1rem;
}

dt {
  color: var(--text-muted);
}

dd {
  margin: 0;
  user-select: text;
  word-break: break-all;
}

.segmented {
  display: inline-flex;
  justify-self: start;
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
  padding: 0.125rem;
  gap: 0.125rem;
  background: var(--bg-subtle);
}

.segmented button {
  border-color: transparent;
  background: transparent;
  padding: 0.125rem 0.75rem;
}

.segmented button.on {
  background: var(--bg);
  border-color: var(--border);
  font-weight: 600;
}

.unsaved {
  display: flex;
  justify-content: space-between;
  align-items: flex-start;
  gap: 1rem;
  margin: 0 0 0.75rem;
  padding: 0.625rem 0.75rem;
  border: 0.0625rem solid var(--danger);
  border-radius: var(--radius);
  background: var(--diff-del);
}

.unsaved ul {
  margin: 0.25rem 0 0;
  padding-left: 1.125rem;
}

.unsaved-actions {
  display: flex;
  gap: 0.375rem;
  flex-shrink: 0;
}

.message {
  padding: 0.375rem 0.625rem;
  border-radius: var(--radius);
  background: var(--diff-add);
  user-select: text;
}

.message.error,
.error {
  color: var(--danger);
}

.message.error {
  background: var(--diff-del);
}
</style>
