import { useState } from "react"
import { Link, useNavigate, useOutletContext } from "react-router"
import {
  ArchiveRestore,
  FilePenLine,
  Bookmark,
  LogOut,
  MessageSquare,
  Pencil,
  Plus,
  Search,
  Trash2,
  Tags,
} from "lucide-react"
import { Button } from "@/components/ui/button"
import { Input } from "@/components/ui/input"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogTitle,
} from "@/components/ui/dialog"
import { Empty, Failure, Loading, useTitle } from "@/components/common"
import {
  errorMessage,
  useResource,
  write,
  type AdminSummary,
  type Draft,
} from "@/lib/api"
import { dateLabel, endpoints, paths } from "@/lib/site"

type Action = { kind: "unpublish" | "delete"; post: AdminSummary }
const statuses = [
  { id: "all", label: "全部" },
  { id: "published", label: "已发布" },
  { id: "draft", label: "草稿" },
]
export function AdminList() {
  useTitle("写作台")
  const navigate = useNavigate()
  const { onLogout } = useOutletContext<{ onLogout: () => void }>()
  const [revision, refresh] = useState(0)
  const [status, setStatus] = useState("all")
  const [q, setQ] = useState("")
  const [action, setAction] = useState<Action | null>(null)
  const [busy, setBusy] = useState(false)
  const [message, setMessage] = useState("")
  const { data, error } = useResource<AdminSummary[]>(
    endpoints.adminPosts,
    revision,
  )
  async function run(job: () => Promise<void>) {
    if (busy) return
    setBusy(true)
    setMessage("")
    try {
      await job()
    } catch (e) {
      setMessage(errorMessage(e))
    } finally {
      setBusy(false)
    }
  }
  async function confirm() {
    if (!action) return
    await run(async () => {
      const { post, kind } = action
      await write(
        kind === "delete"
          ? endpoints.draft(post.id)
          : endpoints.action(post.id, "unpublish"),
        kind === "delete" ? "DELETE" : "POST",
        { version: post.version },
      )
      setAction(null)
      refresh((n) => n + 1)
    })
  }
  const results = data?.filter(
    (p) =>
      (status === "all" ||
        (status === "published" ? p.published : !p.published)) &&
      (p.title || "无标题草稿")
        .toLocaleLowerCase()
        .includes(q.toLocaleLowerCase().trim()),
  )
  return (
    <section className="wrap document-page studio-list">
      <header className="studio-heading">
        <h1>写作台</h1>
        <p>整理草稿，发布新的手记。</p>
        <div className="button-row">
          <Button asChild variant="outline">
            <Link to={paths.adminGuestbook}>
              <MessageSquare />
              留言管理
            </Link>
          </Button>
          <Button asChild variant="outline">
            <Link to={paths.adminCategories}>
              <Tags />
              主题管理
            </Link>
          </Button>
          <Button asChild variant="outline">
            <Link to={paths.adminAbout}>
              <FilePenLine />
              编辑关于页
            </Link>
          </Button>
          <Button
            variant="outline"
            disabled={busy}
            onClick={() =>
              run(async () => {
                await write(endpoints.session, "DELETE")
                onLogout()
              })
            }
          >
            <LogOut />
            退出登录
          </Button>
          <Button
            disabled={busy}
            onClick={() =>
              run(async () => {
                const draft = await write<Draft>(endpoints.adminPosts, "POST")
                navigate(paths.write(draft.id))
              })
            }
          >
            <Plus />
            新建文章
          </Button>
        </div>
      </header>
      <div className="studio-tools">
        <div className="status-filter" role="group" aria-label="文章状态">
          {statuses.map((s) => (
            <button
              key={s.id}
              aria-pressed={status === s.id}
              onClick={() => setStatus(s.id)}
            >
              {s.label}
            </button>
          ))}
        </div>
        <label className="search-field">
          <Search />
          <Input
            placeholder="按标题查找…"
            aria-label="按标题查找"
            value={q}
            onChange={(e) => setQ(e.target.value)}
          />
        </label>
      </div>
      {message && !action && (
        <p className="form-error" role="alert">
          {message}
        </p>
      )}
      {error ? (
        <Failure error={error} retry={() => refresh((n) => n + 1)} />
      ) : !results ? (
        <Loading />
      ) : !results.length ? (
        data?.length ? (
          <Empty filtered>没有符合条件的手记。</Empty>
        ) : (
          <Empty>还没有手记，点击「新建文章」开始写作。</Empty>
        )
      ) : (
        <div className="manage-list">
          {results.map((p) => (
            <article className="manage-row" key={p.id}>
              <img
                src={p.cover}
                alt=""
                loading="lazy"
                width="104"
                height="70"
              />
              <div className="manage-main">
                <h2>
                  <Link to={paths.write(p.id)}>{p.title || "无标题草稿"}</Link>
                </h2>
                <div className="manage-meta">
                  <span className="manage-status" data-published={p.published}>
                    {p.published ? "已发布" : "草稿"}
                  </span>
                  {p.hasChanges && <span>有未发布修改</span>}
                  {p.featured && (
                    <span className="feature-tag">
                      <Bookmark size={12} />
                      首页精选
                    </span>
                  )}
                  <span>{p.category}</span>
                  <time dateTime={new Date(p.updatedAt).toISOString()}>
                    {dateLabel(p.updatedAt)}
                  </time>
                </div>
              </div>
              <div
                className="manage-actions"
                role="group"
                aria-label="手记操作"
              >
                <Button asChild variant="outline" size="sm">
                  <Link
                    to={paths.write(p.id)}
                    aria-label={`编辑：${p.title || "无标题草稿"}`}
                  >
                    <Pencil />
                    编辑
                  </Link>
                </Button>
                <Button
                  size="sm"
                  variant="ghost"
                  title={
                    p.featured
                      ? "已是首页精选"
                      : p.published
                        ? "设为首页精选"
                        : "发布后可设为首页精选"
                  }
                  aria-label={`设为首页精选：${p.title || "无标题草稿"}`}
                  disabled={busy || !p.published || p.featured}
                  onClick={() =>
                    run(async () => {
                      await write(endpoints.action(p.id, "feature"), "POST", {
                        version: p.version,
                      })
                      refresh((n) => n + 1)
                    })
                  }
                >
                  <Bookmark />
                  精选
                </Button>
                <Button
                  size="sm"
                  variant="ghost"
                  title={p.published ? "撤回到草稿" : "当前已是草稿"}
                  aria-label={`撤回：${p.title || "无标题草稿"}`}
                  disabled={busy || !p.published}
                  onClick={() => {
                    setMessage("")
                    setAction({ kind: "unpublish", post: p })
                  }}
                >
                  <ArchiveRestore />
                  撤回
                </Button>
                <Button
                  className="action-delete"
                  size="sm"
                  variant="ghost"
                  title="删除文章"
                  aria-label={`删除：${p.title || "无标题草稿"}`}
                  disabled={busy}
                  onClick={() => {
                    setMessage("")
                    setAction({ kind: "delete", post: p })
                  }}
                >
                  <Trash2 />
                  删除
                </Button>
              </div>
            </article>
          ))}
        </div>
      )}
      <Dialog
        open={!!action}
        onOpenChange={(open) => {
          if (!open && !busy) setAction(null)
        }}
      >
        <DialogContent className="journal-dialog">
          <DialogTitle>
            {action?.kind === "delete" ? "删除这篇文章？" : "撤回到草稿？"}
          </DialogTitle>
          <DialogDescription>
            《{action?.post.title || "无标题草稿"}》
            {action?.kind === "delete"
              ? "的草稿和公开版本将永久删除。"
              : "将从博客中下架，仍可在写作台继续编辑。"}
          </DialogDescription>
          {message && (
            <p className="form-error" role="alert">
              {message}
            </p>
          )}
          <DialogFooter>
            <Button
              variant="outline"
              onClick={() => setAction(null)}
              disabled={busy}
            >
              取消
            </Button>
            <Button
              variant={action?.kind === "delete" ? "destructive" : "default"}
              onClick={confirm}
              disabled={busy}
            >
              {action?.kind === "delete" ? "确认删除" : "确认撤回"}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </section>
  )
}
