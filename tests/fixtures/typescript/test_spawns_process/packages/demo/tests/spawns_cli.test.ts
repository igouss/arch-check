import { spawnSync } from "node:child_process";

export function runsCli() {
  return spawnSync("demo", ["--version"]);
}
