// Gateway: Settings, IDEs, updates, the git log, crash reports and feedback.
import { invoke } from "@tauri-apps/api/core";
import type { ForgeKind } from "./forge";

/** What runs on a host. The app only signs in to Gitea and Forgejo; it reads no requests there. */
export type HostKind = ForgeKind | "gitea";

/** One git command the app ran, as the backend logged it (masked). */
export interface GitCall {
  /** Milliseconds since the Unix epoch. */
  startedMs: number;
  durationMs: number;
  repo: string;
  args: string;
  /** null when git could not start or was killed. */
  exitCode: number | null;
  /** Changes refs, the index, the work tree or config; false for plain reads. */
  changes: boolean;
  output: string;
}

export type IdeKind = "jetBrains" | "vsCode" | "zed" | "sublime" | "custom";

export interface Ide {
  id: string;
  name: string;
  kind: IdeKind;
  version: string | null;
  path: string;
}

export interface IdeChoice {
  id: string;
  name: string;
  path: string | null;
  command: string | null;
}

export type ThemePref = "system" | "light" | "dark";

/** The colour palette (src/palettes.css); "classic" is the one the app started with. */
export type PalettePref = "classic" | "graphite" | "paper" | "harbor" | "violet";

/** Colours picked for how someone sees them: "universal" for everyone, then without red, green, blue or any. */
export type ColorVision = "usual" | "universal" | "protan" | "deutan" | "tritan" | "mono";
/** What can follow the system's accessibility settings. */
export type DisplayChoice = "colorVision" | "laneShapes" | "highContrast" | "textScale";
/** What the system says about them; null where it has nothing to say. */
export type SystemDisplay = { [K in DisplayChoice]: Settings[K] | null };
/** How high rows are. */
export type Density = "compact" | "normal" | "comfortable";

export interface Settings {
  staleDays: number;
  refreshOnFocus: boolean;
  githubOnFocus: boolean;
  /** Fetch every remote this often while the window has focus; 0 turns automatic fetching off. */
  fetchMinutes: number;
  /** Days deleted branches and dropped stashes stay in the Archive; 0 keeps them. */
  archiveDays: number;
  theme: ThemePref;
  palette: PalettePref;
  colorVision: ColorVision;
  /** A shape per lane for the dots of the graph. */
  laneShapes: boolean;
  highContrast: boolean;
  /** In percent; the text only, where zoom scales the whole window. */
  textScale: number;
  /** Which of those four were picked by hand; the others follow the system. */
  ownDisplay: DisplayChoice[];
  /** The sign-in's chime and the keys of a progress bar. */
  sounds: boolean;
  density: Density;
  ide: IdeChoice | null;
  repoIde: Record<string, IdeChoice>;
  /** Default branch, naming and layout per repository, keyed by its path. */
  repoBranching: Record<string, RepoBranching>;
  /** The command last run on a commit, keyed by the repository's path. */
  repoCommand: Record<string, string>;
  /** Authors' GitHub pictures in the graph; initials only when off. */
  authorPictures: boolean;
  /** Stashes as rows of their own in the graph. */
  graphStashes: boolean;
  /** How much goes into the log files; empty means the build's default. */
  logLevel: LogLevel;
  /** Hosts other than github.com and gitlab.com, and what runs there. */
  forgeHosts: Record<string, HostKind>;
  /** Offer to report crashes and uncaught errors; nothing is sent without the user seeing it. */
  offerReports: boolean;
  /** Look for newer versions of Git Manager and git now and then. */
  checkUpdates: boolean;
  /** At start, offer to install missing tools and newer versions found. */
  askAtStartup: boolean;
  /** Which releases the update check offers: pre-releases too, full ones only, or "" for the build's default. */
  releaseChannel: "" | "pre" | "stable";
  /** Mention Git Manager in new requests and releases. */
  supportRequests: boolean;
  /** The same in new commits. */
  supportCommits: boolean;
  /** The whole window's zoom, 1 for 100 %. */
  zoom: number;
}

/** A tool Git Manager runs (Settings › Updates). */
export interface Tool {
  id: "git" | "gcm";
  name: string;
  purpose: string;
  /** Null when it is missing. */
  version: string | null;
  path: string | null;
  latest: string | null;
  outdated: boolean;
  /** git is GitHub Desktop's own copy: installing Git is offered. */
  desktopCopy: boolean;
  /** Git Manager can install or update it itself. */
  canInstall: boolean;
  /** Where to get it by hand. */
  page: string;
}

/** This build's version and the newest release. */
export interface AppVersion {
  version: string;
  latest: string | null;
  outdated: boolean;
  url: string | null;
  error: string | null;
}

export interface UpdateStatus {
  tools: Tool[];
  app: AppVersion;
}

export type LogLevel = "" | "error" | "warn" | "info" | "debug" | "trace";

export type LayoutKind = "" | "simple" | "environments" | "timeboxed" | "custom";

export type Period = "" | "day" | "week" | "sprint";

/** The long-lived branches of a repository; which fields count depends on `kind`. */
export interface BranchLayout {
  kind: LayoutKind;
  /** Where feature branches merge; empty means the default branch. */
  integration: string;
  testing: string;
  production: string;
  period: Period;
  sprintDays: number;
  /** First day of sprint 1, YYYY-MM-DD. */
  sprintStart: string;
}

export interface RepoBranching {
  /** Chosen by hand; empty means detect. */
  defaultBranch: string;
  /** `{type}` and `{name}` are filled in; empty means `{type}/{name}`. */
  pattern: string;
  /** Words kept in `{name}`; 0 means 4. */
  words: number;
  layout: BranchLayout;
}

export interface ResolvedIde {
  choice: IdeChoice | null;
  source: "repo" | "default" | "detected" | "none";
}

export interface AboutInfo {
  version: string;
  gitVersion: string;
  configDir: string;
  /** Where the log files are. */
  logDir: string;
}

/** A panic of the backend, recorded by the panic hook and offered for a report at the next start. */
export interface Crash {
  /** ISO 8601 UTC. */
  at: string;
  version: string;
  os: string;
  thread: string;
  location: string;
  message: string;
  backtrace: string;
}

/** What a report can say about the app and the computer; `log` is masked and empty unless asked for. */
export interface ReportContext {
  version: string;
  os: string;
  gitVersion: string;
  log: string;
}

/** An issue filed from the feedback dialog. */
export interface SentReport {
  number: number;
  url: string;
}

export const appApi = {
  getSettings: () => invoke<Settings>("get_settings"),
  saveSettings: (settings: Settings) => invoke<Settings>("save_settings", { settings }),
  detectIdes: (rescan = false) => invoke<Ide[]>("detect_ides", { rescan }),
  resolveIde: (repo: string) => invoke<ResolvedIde>("resolve_ide", { repo }),
  testIde: (repo: string, choice: IdeChoice) => invoke<null>("test_ide", { repo, choice }),
  systemDisplay: () => invoke<SystemDisplay>("system_display"),
  aboutInfo: () => invoke<AboutInfo>("about_info"),
  /** The tools and, `online`, newer versions; `force` asks GitHub again. */
  updateStatus: (online: boolean, force = false) => invoke<UpdateStatus>("update_status", { online, force }),
  /** Installs or updates a tool; returns what happened. */
  installTool: (id: Tool["id"]) => invoke<string>("install_tool", { id }),
  gitLog: () => invoke<GitCall[]>("git_log"),
  openLogFolder: () => invoke<void>("open_log_folder"),
  /** Writes a line to the backend's log file. Never throws. */
  logFrontend: (level: "error" | "warn" | "info", message: string) =>
    invoke<void>("log_frontend", { level, message }).catch(() => undefined),
  takeCrashReports: () => invoke<Crash[]>("take_crash_reports"),
  reportContext: (logLines: number) => invoke<ReportContext>("report_context", { logLines }),
  sendFeedback: (login: string, title: string, body: string) =>
    invoke<SentReport>("send_feedback", { login, title, body }),
  /** `path`: a repository's folder or a file in one; the backend finds the repository and its IDE. */
  openInIde: (path: string, line?: number) => invoke<null>("open_in_ide", { path, line: line ?? null }),
  openInTerminal: (path: string) => invoke<null>("open_in_terminal", { path }),
  openFolder: (path: string) => invoke<null>("open_folder", { path }),
  /** False when the file is not of a type known to be harmless: it is shown in its folder instead. */
  openFile: (path: string) => invoke<boolean>("open_file", { path }),
  /** Gives the native title bar these colors (Windows 11; ignored elsewhere). */
  setTitleBarColor: (background: string, text: string) => invoke<void>("set_title_bar_color", { background, text }),
};
