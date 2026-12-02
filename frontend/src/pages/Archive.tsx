import { useEffect, useState } from "react"
import { useSearchParams } from "react-router"
import { ChevronLeft, ChevronRight, Search, X } from "lucide-react"
import { Button } from "@/components/ui/button"
import { Input } from "@/components/ui/input"
import {
  Empty,
  Failure,
  Filters,
  Loading,
  PostCard,
  useTitle,
} from "@/components/common"
import { type Page, useResource } from "@/lib/api"
import { endpoints, limits, site } from "@/lib/site"
export function ArchivePage() {
  useTitle("文章归档")
  const [params, setParams] = useSearchParams()
  const [revision, refresh] = useState(0)
  const category = params.get("category") ?? ""
  const q = params.get("q") ?? ""
  const [text, setText] = useState(q)
  useEffect(() => setText(q), [q])
  const requestedPage = Number(params.get("page"))
  const page =
    Number.isSafeInteger(requestedPage) && requestedPage > 0 ? requestedPage : 1
  const filtered = Boolean(q || category)
  const { data, error } = useResource<Page>(
    endpoints.browse({ category, q, page }),
    revision,
  )
  function update(name: string, value: string) {
    const next = new URLSearchParams(params)
    if (name !== "page") next.delete("page")
    if (value) next.set(name, value)
    else next.delete(name)
    setParams(next)
  }
  return (
    <div className="wrap document-page">
      <header className="page-head">
        <h1>文章归档</h1>
        <p>{site.archiveIntro}</p>
      </header>
      {((data?.total ?? 0) > 0 || filtered) && (
        <div className="archive-tools">
          <Filters value={category} onChange={(c) => update("category", c)} />
          <form
            className="search-field"
            onSubmit={(e) => {
              e.preventDefault()
              update("q", text.trim())
            }}
          >
            <Search />
            <Input
              value={text}
              maxLength={limits.searchChars}
              onChange={(e) => setText(e.target.value)}
              placeholder="查找手记…"
              aria-label="查找手记"
            />
            {text && (
              <button
                type="button"
                aria-label="清除搜索"
                onClick={() => {
                  setText("")
                  update("q", "")
                }}
              >
                <X size={16} />
              </button>
            )}
            <button type="submit" className="sr-only">
              搜索
            </button>
          </form>
        </div>
      )}
      {error ? (
        <Failure error={error} retry={() => refresh((n) => n + 1)} />
      ) : !data ? (
        <Loading />
      ) : !data.total && !filtered ? (
        <Empty />
      ) : (
        <>
          <p className="archive-count">
            {q ? `“${q}”的搜索结果` : category || "全部手记"} · {data.total} 篇
          </p>
          {data.posts.length ? (
            <div className="posts-grid">
              {data.posts.map((p) => (
                <PostCard post={p} key={p.id} />
              ))}
            </div>
          ) : (
            <Empty filtered>
              没有符合条件的手记。{" "}
              <button
                type="button"
                className="reset-filters"
                onClick={() => setParams({})}
              >
                清除筛选
              </button>
            </Empty>
          )}
          {data.pages > 1 && (
            <nav className="pager" aria-label="归档分页">
              <Button
                variant="outline"
                disabled={data.page === 1}
                onClick={() => update("page", String(data.page - 1))}
              >
                <ChevronLeft />
                上一页
              </Button>
              <span>
                {data.page} / {data.pages}
              </span>
              <Button
                variant="outline"
                disabled={data.page === data.pages}
                onClick={() => update("page", String(data.page + 1))}
              >
                下一页
                <ChevronRight />
              </Button>
            </nav>
          )}
        </>
      )}
    </div>
  )
}
