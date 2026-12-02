import { useCallback, useEffect, useRef, useState } from "react"
import {
  ApiError,
  errorMessage,
  write,
  type AdminMeta,
  type EditableContent,
} from "@/lib/api"
import { view } from "@/lib/site"

type Status = "saved" | "dirty" | "saving" | "error"
export function useDraftSave(
  endpoint: string,
  initial: AdminMeta,
  snapshot: () => EditableContent,
  composing: () => boolean,
) {
  const [meta, setMeta] = useState<AdminMeta>(initial)
  const [status, setStatus] = useState<Status>("saved")
  const [error, setError] = useState<Error | null>(null)
  const version = useRef(initial.version)
  const sequence = useRef(0)
  const saved = useRef(0)
  const mounted = useRef(true)
  const conflict = useRef(false)
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined)
  const queue = useRef<Promise<void>>(Promise.resolve())
  const active = useRef(false)
  const isDirty = useCallback(
    () => sequence.current !== saved.current || active.current,
    [],
  )

  // 同一编辑页的自动保存、手动保存、发布串行执行。只有收到服务端确认的序号才算已保存。
  const persist = useCallback(
    (publish = false) => {
      clearTimeout(timer.current)
      const task = queue.current.then(async () => {
        if (!mounted.current || conflict.current) return false
        const seq = sequence.current
        if (seq === saved.current && !publish) return true
        if (composing()) return false
        active.current = true
        setStatus("saving")
        setError(null)
        try {
          const next = await write<AdminMeta>(endpoint, "PUT", {
            version: version.current,
            publish,
            article: snapshot(),
          })
          version.current = next.version
          saved.current = seq
          if (mounted.current) {
            setMeta(next)
            setStatus(seq === sequence.current ? "saved" : "dirty")
          }
          return true
        } catch (err) {
          if (err instanceof ApiError && err.status === 409)
            conflict.current = true
          if (mounted.current) {
            setError(err instanceof Error ? err : new Error(errorMessage(err)))
            setStatus("error")
          }
          return false
        } finally {
          active.current = false
        }
      })
      queue.current = task.then(() => {})
      return task
    },
    [endpoint, snapshot, composing],
  )

  const changed = useCallback(() => {
    sequence.current++
    if (conflict.current) return
    setStatus("dirty")
    clearTimeout(timer.current)
    // 输入法组合期间延后序列化，避免 Safari 中文候选词尚未提交就保存半个词。
    function autosave() {
      if (composing()) timer.current = setTimeout(autosave, view.saveDelay)
      else void persist()
    }
    timer.current = setTimeout(autosave, view.saveDelay)
  }, [composing, persist])

  useEffect(() => {
    mounted.current = true
    const leaving = (e: BeforeUnloadEvent) => {
      if (isDirty()) {
        e.preventDefault()
        e.returnValue = ""
      }
    }
    window.addEventListener("beforeunload", leaving)
    return () => {
      mounted.current = false
      clearTimeout(timer.current)
      window.removeEventListener("beforeunload", leaving)
    }
  }, [isDirty])
  return { meta, status, error, persist, changed, isDirty }
}
