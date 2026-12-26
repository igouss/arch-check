import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
const resourcesDir = join(__dirname, "../resources");
export function bad(tmpDir: string) {
  readFileSync(join(__dirname, "../src/index.ts"), "utf8");
  writeFileSync("out.txt", "x");
  writeFileSync(join(resourcesDir, "sample.json"), "{}");
  writeFileSync(join(tmpDir, "packages/demo/src/index.ts"), "export const x = 1;");
  const pkg = join(tmpDir, "packages/demo/package.json");
  writeFileSync(pkg, "{}");
}
