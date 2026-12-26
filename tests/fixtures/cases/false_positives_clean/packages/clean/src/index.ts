// mentions fetch(), Date.now(), process.env, console.log, async, any in comment
const msg = "import fs from 'node:fs'; fetch(); window.location; Date.now(); console.log()"
export function check(obj: { window: string; fetch: () => string }): string {
  return obj.window + obj.fetch() + msg
}
export type MenuList = Array<string>
