import { writeFileSync } from "node:fs";

export function writesCwd() {
  writeFileSync("out.txt", "x");
}
