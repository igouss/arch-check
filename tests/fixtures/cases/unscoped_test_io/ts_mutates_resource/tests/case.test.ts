import { writeFileSync } from "node:fs";
import { join } from "node:path";

const resourcesDir = join(__dirname, "../resources");

export function mutatesResource() {
  writeFileSync(join(resourcesDir, "sample.json"), "{}");
}
