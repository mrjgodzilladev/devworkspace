import { invoke, isTauri } from '@tauri-apps/api/core'
import { demoInvoke } from './demo'
export const native = isTauri()
export const api = <T>(command:string, args:Record<string,unknown> = {}):Promise<T> =>
  native ? invoke<T>(command,args) : demoInvoke(command,args) as Promise<T>
