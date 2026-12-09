/// <reference types="vite/client" />

declare module "virtual:file-icons" {
  /** Icon names (SVG file names without `.svg`) keyed by lower-case file name or extension. */
  const data: {
    file: string;
    names: Record<string, string>;
    exts: Record<string, string>;
    lightNames: Record<string, string>;
    lightExts: Record<string, string>;
  };
  export default data;
}

declare module "*.vue" {
  import type { DefineComponent } from "vue";
  const component: DefineComponent<{}, {}, any>;
  export default component;
}
