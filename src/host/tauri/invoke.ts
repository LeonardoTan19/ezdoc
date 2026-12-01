import { invoke, type InvokeArgs } from "@tauri-apps/api/core"

import {
  emitDebugEvent,
  serializeDebugValue,
  serializeError,
} from "@/lib/debug-events"

/**
 * `invoke` plus a debug event. `label` is the name shown in the event and
 * defaults to the command; the dispatch command `engine` passes `engine:<method>`
 * so engine calls stay distinguishable in the panel.
 */
export async function trackedInvoke<T>(
  command: string,
  args?: InvokeArgs,
  label: string = command
) {
  const startedAt = performance.now()

  try {
    const result = await invoke<T>(command, args)

    emitDebugEvent({
      id: crypto.randomUUID(),
      kind: "invoke",
      command: label,
      args: serializeDebugValue(args),
      durationMs: Math.round((performance.now() - startedAt) * 100) / 100,
      status: "success",
      result: serializeDebugValue(result),
      timestamp: new Date().toISOString(),
    })

    return result
  } catch (error) {
    emitDebugEvent({
      id: crypto.randomUUID(),
      kind: "invoke",
      command: label,
      args: serializeDebugValue(args),
      durationMs: Math.round((performance.now() - startedAt) * 100) / 100,
      status: "error",
      error: serializeError(error),
      timestamp: new Date().toISOString(),
    })

    throw error
  }
}
