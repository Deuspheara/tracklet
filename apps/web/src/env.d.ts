/// <reference types="vite/client" />

interface ImportMetaEnv {
  /** `tracklet-web@<workspace version>+<commit time>`, set by `vite.config.ts`. */
  readonly TRACKLET_RELEASE: string;
}
