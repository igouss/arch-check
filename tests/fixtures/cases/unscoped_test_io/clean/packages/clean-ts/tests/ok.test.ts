import { readFileSync, writeFileSync } from "node:fs";
import { readdir } from "node:fs/promises";
import { join } from "node:path";

export async function run(
  stateDir: string,
  host: { env: { writeFile: (path: string, content: string) => Promise<void> } },
) {
  readFileSync(join(__dirname, "../fixtures/sample.json"), "utf8");
  readFileSync(join(__dirname, "../resources/sample.json"), "utf8");
  writeFileSync(join(stateDir, "state.json"), "{}");
  await host.env.writeFile("src/not-fs.ts", "ok");
  await readdir(join(stateDir, "test"));
  return readFileSync(join(stateDir, "state.json"), "utf8");
}
