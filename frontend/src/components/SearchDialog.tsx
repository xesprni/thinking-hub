import { useEffect, useState } from "react"
import { Link } from "react-router"
import { Search } from "lucide-react"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogTitle,
} from "./ui/dialog"
import { Input } from "./ui/input"
import { Category, Empty, Failure, Loading } from "./common"
import { endpoints, limits, paths, view } from "@/lib/site"
import { useResource, type Page } from "@/lib/api"

export function SearchDialog({
  open,
  onOpenChange,
  trigger,
}: {
  open: boolean
  onOpenChange: (open: boolean) => void
  trigger: HTMLButtonElement | null
}) {
  const [opener] = useState(() => {
    const focused = document.activeElement
    return focused instanceof HTMLElement && focused !== document.body
      ? focused
      : trigger
  })
  const [query, setQuery] = useState("")
  const [term, setTerm] = useState("")
  const [revision, refresh] = useState(0)
  useEffect(() => {
    const timer = window.setTimeout(
      () => setTerm(query.trim()),
      view.searchDelay,
    )
    return () => clearTimeout(timer)
  }, [query])
  const { data, error } = useResource<Page>(
    open ? endpoints.browse({ q: term, limit: view.searchCount }) : null,
    revision,
  )
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent
        className="journal-dialog search-dialog"
        onCloseAutoFocus={(event) => {
          event.preventDefault()
          const target = opener?.isConnected ? opener : trigger
          target?.focus({ preventScroll: true })
        }}
      >
        <DialogTitle>搜索手记</DialogTitle>
        <DialogDescription className="sr-only">
          按文章标题、摘要或分类搜索。
        </DialogDescription>
        <label className="search-field">
          <Search />
          <Input
            autoFocus
            maxLength={limits.searchChars}
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="搜索标题、摘要或分类…"
            aria-label="搜索标题、摘要或分类"
          />
        </label>
        <div className="search-results" aria-live="polite">
          {error ? (
            <Failure error={error} retry={() => refresh((n) => n + 1)} />
          ) : !data || term !== query.trim() ? (
            <Loading />
          ) : (
            <>
              {(term || data.total > 0) && (
                <p className="result-label">
                  {term ? `找到 ${data.total} 篇手记` : "最近发布"}
                </p>
              )}
              {data.posts.map((p) => (
                <Link
                  key={p.id}
                  to={paths.post(p.id)}
                  onClick={() => onOpenChange(false)}
                >
                  <strong>{p.title}</strong>
                  <Category value={p.category} />
                </Link>
              ))}
              {!data.total &&
                (term ? (
                  <Empty filtered>没有找到相关手记，试试其他关键词。</Empty>
                ) : (
                  <Empty />
                ))}
              {data.total > data.posts.length && (
                <Link
                  to={`${paths.archive}?q=${encodeURIComponent(term)}`}
                  onClick={() => onOpenChange(false)}
                >
                  查看全部结果
                </Link>
              )}
            </>
          )}
        </div>
      </DialogContent>
    </Dialog>
  )
}
