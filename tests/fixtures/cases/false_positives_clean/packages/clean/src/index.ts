// Comments mentioning fetch requests, process config, async workflows, or any values remain allowed.
const POLICY_NOTE =
  "Keep domain logic free of host imports, window globals, console output, and async work.";

export function describeWindow(config: { window: string; fetch: () => string }): string {
  return `${config.window}:${config.fetch()}:${POLICY_NOTE}`;
}

export type MenuList = Array<string>;
