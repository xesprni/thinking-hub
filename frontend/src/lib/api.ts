import { useEffect, useRef, useState } from "react"
import type { JSONContent } from "@tiptap/react"
import { endpoints, limits } from "./site"

export type PageContent = {
  title: string
  excerpt: string
  cover: string
  body: JSONContent
}
export type EditableContent = PageContent & {
  category?: string
  aiPercentage?: number
}
export type Article = EditableContent & { category: string }
export type Summary = Omit<Article, "body" | "aiPercentage"> & {
  id: string
  publishedAt: number | null
  minutes: number
  featured: boolean
}
export type AdminMeta = {
  version: number
  published: boolean
  hasChanges: boolean
  updatedAt: number
}
export type AdminSummary = Summary & AdminMeta
export type Detail = Pick<
  Summary,
  "id" | "publishedAt" | "minutes" | "featured"
> & { article: Article }
export type Draft = Detail & AdminMeta
export type EditorDraft = AdminMeta & { article: EditableContent }
export type Page = {
  posts: Summary[]
  total: number
  page: number
  pages: number
  featured: Summary | null
}
export class ApiError extends Error {
  constructor(
    message: string,
    readonly status: number,
  ) {
    super(message)
  }
}

export async function request<T>(
  url: string,
  options: RequestInit = {},
): Promise<T> {
  let response: Response
  try {
    response = await fetch(url, { credentials: "same-origin", ...options })
  } catch (error) {
    if (options.signal?.aborted) throw error
    throw new ApiError("网络连接中断，请重试。", 0)
  }
  if (!response.ok) {
    const data = await response.json().catch(() => null)
    const fallback =
      response.status === 413
        ? "文件或正文超过大小限制。"
        : "暂时无法完成操作，请稍后重试。"
    throw new ApiError(data?.error || fallback, response.status)
  }
  return response.status === 204 ? (undefined as T) : response.json()
}
export const write = <T>(url: string, method: string, value?: unknown) =>
  request<T>(url, {
    method,
    ...(value === undefined
      ? {}
      : {
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify(value),
        }),
  })
export async function uploadPhoto(file: File) {
  if (file.size > limits.imageBytes)
    throw new Error(`请选择 ${limits.imageBytes / 1024 ** 2} MB 以内的图片。`)
  return (
    await request<{ src: string }>(endpoints.media, {
      method: "POST",
      body: file,
    })
  ).src
}

type Resource<T> = { data?: T; error?: Error }
export function useResource<T>(url: string | null, revision = 0): Resource<T> {
  const key = `${url}:${revision}`
  const [result, setResult] = useState<Resource<T> & { key: string }>(() => {
    const initial = document.getElementById("journal-data")
    if (url && initial instanceof HTMLTemplateElement && initial.dataset.url === url) {
      try {
        return { key, data: JSON.parse(initial.content.textContent ?? "") as T }
      } catch {
        // 模板和前端来自不同部署版本时，仍可通过接口加载。
      }
    }
    return { key: "" }
  })
  const initialKey = useRef(result.key)
  useEffect(() => {
    if (!url) return
    if (initialKey.current === key) {
      initialKey.current = ""
      return
    }
    // 切换搜索词或路由时取消旧请求，慢响应不会覆盖新页面。
    const controller = new AbortController()
    request<T>(url, { signal: controller.signal }).then(
      (data) => {
        if (!controller.signal.aborted) setResult({ key, data })
      },
      (error) => {
        if (!controller.signal.aborted) setResult({ key, error })
      },
    )
    return () => controller.abort()
  }, [url, key])
  return result.key === key ? result : {}
}
export const errorMessage = (error: unknown) =>
  error instanceof Error ? error.message : "操作失败，请重试。"
