type OpenRecoverOperation =
  | 'cases.list' | 'cases.create' | 'cases.snapshot' | 'devices.list'
  | 'image.inspect' | 'filesystem.inspect' | 'filesystem.deleted'
  | 'lab.generate' | 'lab.run' | 'lab.report' | 'scan.run' | 'acquire.run';

interface DefaultPathsInfo {
  defaultOutput: string;
  recycleBins: string[];
}

interface OpenRecoverBridge {
  invoke(operation: OpenRecoverOperation, payload?: Record<string, unknown>): Promise<unknown>;
  selectFile(): Promise<string | null>;
  selectDirectory(): Promise<string | null>;
  defaultPaths?(): Promise<DefaultPathsInfo>;
  readImageDataUrl?(filePath: string): Promise<string | null>;
  revealFile?(filePath: string): Promise<void>;
}

declare interface Window { openRecover: OpenRecoverBridge; }
