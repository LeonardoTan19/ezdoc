import { invoke, type InvokeArgs } from "@tauri-apps/api/core"

import {
  emitDebugEvent,
  serializeDebugValue,
  serializeError,
} from "@/lib/debug-events"

/**
 * `invoke` + debug 事件。`label` 是事件里显示的名字，缺省为命令名——分发命令
 * `engine` 传 `engine:<method>`，否则所有引擎调用在面板里都叫 `engine`。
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
