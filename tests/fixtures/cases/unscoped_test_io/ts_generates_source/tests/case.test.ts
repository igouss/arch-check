import { writeFileSync } from "node:fs";
import { join } from "node:path";

export function generatesSource(tmpDir: string) {
  const pkg = join(tmpDir, "packages/demo/package.json");
  writeFileSync(pkg, "{}");
}
