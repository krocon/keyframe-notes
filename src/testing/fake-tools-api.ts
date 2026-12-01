import { ToolsApi } from '../app/core/tools/tools-api';
import { ToolStatus, ToolsReport } from '../app/core/tools/tools.models';

export function tool(over: Partial<ToolStatus> = {}): ToolStatus {
  return {
    state: 'ok',
    version: '1.0',
    path: '/opt/bin/x',
    name: null,
    configured: false,
    ...over,
  };
}

export const MISSING: ToolStatus = {
  state: 'missing',
  version: null,
  path: null,
  name: null,
  configured: false,
};

export function report(over: Partial<ToolsReport> = {}): ToolsReport {
  return {
    ytDlp: tool({ version: '2026.11.23', path: '/opt/homebrew/bin/yt-dlp' }),
    ffmpeg: tool({ version: '9.1', path: '/opt/homebrew/bin/ffmpeg' }),
    jsRuntime: tool({ version: '2.9.8', path: '/opt/homebrew/bin/deno', name: 'deno' }),
    whisper: MISSING,
    ytDlpOutdated: false,
    searched: ['/opt/homebrew/bin', '/usr/bin'],
    ...over,
  };
}

/**
 * Test double for {@link ToolsApi} – never import in production code. Each call to
 * `status()` waits until the test answers it with `resolve`/`reject` (by call index), so
 * tests decide the order in which answers arrive.
 */
export class FakeToolsApi extends ToolsApi {
  readonly calls: { resolve(r: ToolsReport): void; reject(e: unknown): void }[] = [];

  status(): Promise<ToolsReport> {
    return new Promise<ToolsReport>((resolve, reject) => this.calls.push({ resolve, reject }));
  }
}
