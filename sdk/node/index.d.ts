import type { IncomingMessage, ServerResponse } from "node:http";

export function bpfAgent(
  socketPath?: string,
): (req: IncomingMessage, res: ServerResponse, next: () => void) => void;
