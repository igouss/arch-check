import { readFileSync } from "node:fs";
import { readdir } from "node:fs/promises";
import { join } from "node:path";
export async function run(stateDir: string) {
  await readdir(join(stateDir, "test"));
  return readFileSync(join(stateDir, "state.json"), "utf8");
}
