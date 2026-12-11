// feature-map-managed-plugin:v1
// Connects OpenCode tool and prompt lifecycle hooks to the local `feature-map` CLI.
// Everything is fail-open: errors never block your session.

import { execFileSync } from "node:child_process";

function runFeatureMapHook(event: string, payload: Record<string, unknown>): { context?: string; block?: boolean; reason?: string } {
  try {
    const out = execFileSync("feature-map", ["hook", event, "--host", "opencode"], {
      input: JSON.stringify({ host: "opencode", event, ...payload }),
      encoding: "utf8",
      timeout: 3000,
      stdio: ["pipe", "pipe", "ignore"],
    });
    const trimmed = out.trim();
    if (!trimmed) return {};
    return JSON.parse(trimmed);
  } catch {
    return {};
  }
}

export const FeatureMapPlugin = async ({ directory }: { directory: string }) => {
  return {
    "tool.execute.before": async (input: { tool: string; sessionID?: string; args?: Record<string, unknown> }, output: { args?: Record<string, unknown> }) => {
      const res = runFeatureMapHook("pre-tool-use", {
        sessionId: input.sessionID || "opencode-default",
        cwd: directory,
        tool: input.tool,
        args: output.args || input.args || {},
      });
      if (res.block && res.reason) {
        throw new Error(res.reason);
      }
    },
    "tool.execute.after": async (input: { tool: string; sessionID?: string; args?: Record<string, unknown> }, output: { output?: string }) => {
      const res = runFeatureMapHook("post-tool-use", {
        sessionId: input.sessionID || "opencode-default",
        cwd: directory,
        tool: input.tool,
        args: input.args || {},
        output: output.output || "",
      });
      if (res.context && typeof output.output === "string") {
        output.output = `${output.output}\n\n${res.context}`;
      }
    },
  };
};

export default FeatureMapPlugin;
