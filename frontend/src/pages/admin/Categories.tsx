import { useEffect, useRef, useState, type FormEvent } from "react"
import { Link } from "react-router"
import { ChevronLeft, Pencil, Plus, Trash2 } from "lucide-react"
import { Empty, Failure, Loading, useTitle } from "@/components/common"
import { Button } from "@/components/ui/button"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogTitle,
} from "@/components/ui/dialog"
import { Input } from "@/components/ui/input"
import { ApiError, errorMessage, useResource, write } from "@/lib/api"
import { type ArticleCategory, useCategories } from "@/lib/categories"
import { defaults, endpoints, limits, paths } from "@/lib/site"

type ManagedCategory = ArticleCategory & { postCount: number }
type Action = { kind: "rename" | "remove"; topic: ManagedCategory }

export default function CategoryManager() {
  useTitle("主题管理")
  const categories = useCategories()
  const [revision, setRevision] = useState(0)
  const { data, error } = useResource<ManagedCategory[]>(
    endpoints.adminCategories,
    revision,
  )
  const [newName, setNewName] = useState("")
  const [action, setAction] = useState<Action | null>(null)
  const [name, setName] = useState("")
  const [replacement, setReplacement] = useState(defaults.uncategorized)
  const [busy, setBusy] = useState(false)
  const [failure, setFailure] = useState("")
  const [status, setStatus] = useState("")
  const newNameInput = useRef<HTMLInputElement>(null)
  const opener = useRef<HTMLButtonElement>(null)
  const current = data?.find((c) => c.id === action?.topic.id)
  const postCount = current?.postCount ?? action?.topic.postCount ?? 0
  const destination = data?.some((c) => c.name === replacement)
    ? replacement
    : defaults.uncategorized
  useEffect(() => {
    if (action && data && current?.name !== action.topic.name) {
      setAction(null)
      setFailure("分类已在别处更改，请重新选择。")
    }
  }, [action, data, current])

  function reload() {
    setRevision((v) => v + 1)
    categories.refresh()
  }
  function edit(
    kind: Action["kind"],
    topic: ManagedCategory,
    button: HTMLButtonElement,
  ) {
    opener.current = button
    setFailure("")
    setStatus("")
    setName(topic.name)
    setReplacement(defaults.uncategorized)
    setAction({ kind, topic })
  }
  function dismiss() {
    if (busy) return
    setFailure("")
    setAction(null)
  }
  async function submit(event: FormEvent) {
    event.preventDefault()
    if (busy) return
    setBusy(true)
    setFailure("")
    setStatus("")
    try {
      if (!action) {
        await write(endpoints.adminCategories, "POST", { name: newName.trim() })
        setStatus(`已新增「${newName.trim()}」。`)
        setNewName("")
      } else {
        const endpoint = endpoints.adminCategory(action.topic.id)
        const expectedName = action.topic.name
        if (action.kind === "rename") {
          await write(endpoint, "PUT", { expectedName, name: name.trim() })
          setStatus(`「${expectedName}」已改名为「${name.trim()}」。`)
        } else {
          await write(endpoint, "DELETE", {
            expectedName,
            replacement: postCount ? destination : null,
          })
          setStatus(`已删除「${expectedName}」。`)
        }
        setAction(null)
      }
      reload()
    } catch (err) {
      setFailure(errorMessage(err))
      if (
        err instanceof ApiError &&
        (err.status === 409 || action?.kind === "remove")
      )
        reload()
    } finally {
      setBusy(false)
    }
  }

  return (
    <section className="wrap document-page category-manager">
      <Link className="back-link" to={paths.admin}>
        <ChevronLeft />
        返回写作台
      </Link>
      <header className="page-head">
        <h1>主题管理</h1>
        <p>管理文章分类。改名会同步到草稿和已发布的手记。</p>
      </header>
      <form className="category-create" onSubmit={submit}>
        <label className="field" htmlFor="new-category">
          新分类名称
          <Input
            id="new-category"
            ref={newNameInput}
            disabled={busy}
            value={newName}
            maxLength={limits.categoryChars}
            required
            onChange={(e) => setNewName(e.target.value)}
          />
        </label>
        <Button type="submit" disabled={busy || !newName.trim()}>
          <Plus />
          新增分类
        </Button>
      </form>
      <p className="category-feedback" role="status">
        {status}
      </p>
      {failure && !action && (
        <p className="form-error" role="alert">
          {failure}
        </p>
      )}
      {error ? (
        <Failure error={error} retry={reload} />
      ) : !data ? (
        <Loading />
      ) : !data.length ? (
        <Empty>
          还没有文章分类，新文章将归入「{defaults.uncategorized}」。
        </Empty>
      ) : (
        <ul className="category-list" aria-label="文章分类">
          {data.map((topic) => (
            <li key={topic.id}>
              <div className="category-info">
                <strong>{topic.name}</strong>
                <span>{topic.postCount} 篇手记</span>
              </div>
              <div className="button-row">
                <Button
                  variant="outline"
                  size="sm"
                  disabled={busy}
                  aria-label={`改名：${topic.name}`}
                  onClick={(e) => edit("rename", topic, e.currentTarget)}
                >
                  <Pencil />
                  改名
                </Button>
                <Button
                  variant="ghost"
                  size="sm"
                  disabled={busy}
                  aria-label={`删除：${topic.name}`}
                  onClick={(e) => edit("remove", topic, e.currentTarget)}
                >
                  <Trash2 />
                  删除
                </Button>
              </div>
            </li>
          ))}
        </ul>
      )}
      <Dialog
        open={Boolean(action)}
        onOpenChange={(open) => {
          if (!open) dismiss()
        }}
      >
        <DialogContent
          className="journal-dialog"
          onCloseAutoFocus={(event) => {
            event.preventDefault()
            const target = opener.current?.isConnected
              ? opener.current
              : newNameInput.current
            target?.focus({ preventScroll: true })
          }}
        >
          {action && (
            <form className="category-form" onSubmit={submit}>
              <DialogTitle>
                {action.kind === "rename" ? "修改分类名称" : "删除分类"}
              </DialogTitle>
              <DialogDescription>
                {action.kind === "rename"
                  ? `当前名称为「${action.topic.name}」。`
                  : postCount
                    ? `有 ${postCount} 篇手记使用「${action.topic.name}」。删除后，这些手记会归入你选择的分类。`
                    : `「${action.topic.name}」下没有手记，确认删除这个分类？`}
              </DialogDescription>
              {action.kind === "rename" ? (
                <label className="field">
                  新名称
                  <Input
                    value={name}
                    required
                    maxLength={limits.categoryChars}
                    onChange={(e) => setName(e.target.value)}
                  />
                </label>
              ) : (
                postCount > 0 && (
                  <label className="field">
                    将手记移至
                    <select
                      value={destination}
                      onChange={(e) => setReplacement(e.target.value)}
                    >
                      <option>{defaults.uncategorized}</option>
                      {data
                        ?.filter((c) => c.id !== action.topic.id)
                        .map((c) => (
                          <option key={c.id}>{c.name}</option>
                        ))}
                    </select>
                  </label>
                )
              )}
              {failure && (
                <p className="form-error" role="alert">
                  {failure}
                </p>
              )}
              <DialogFooter>
                <Button
                  type="button"
                  variant="outline"
                  disabled={busy}
                  onClick={dismiss}
                >
                  取消
                </Button>
                <Button
                  type="submit"
                  variant={action.kind === "remove" ? "destructive" : "default"}
                  disabled={
                    busy ||
                    (action.kind === "rename" &&
                      (!name.trim() || name.trim() === action.topic.name))
                  }
                >
                  {action.kind === "rename"
                    ? "保存名称"
                    : postCount
                      ? "迁移并删除"
                      : "确认删除"}
                </Button>
              </DialogFooter>
            </form>
          )}
        </DialogContent>
      </Dialog>
    </section>
  )
}
