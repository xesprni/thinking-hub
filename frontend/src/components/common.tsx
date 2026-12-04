import { useEffect } from "react"
import { Link, useLocation } from "react-router"
import {
  BookOpen,
  CalendarDays,
  Camera,
  ChevronLeft,
  ChevronRight,
  Clock3,
  Layers,
  SearchX,
} from "lucide-react"
import { Button } from "./ui/button"
import { dateLabel, defaults, paths, photoInfo, site } from "@/lib/site"
import { useCategories } from "@/lib/categories"
import type { Summary } from "@/lib/api"

export function useTitle(title = "", description = site.description) {
  const { pathname } = useLocation()
  useEffect(() => {
    document.title = title ? `${title} · ${site.title}` : site.title
    const meta = document.querySelector<HTMLMetaElement>('meta[name="description"]')
    if (!meta) return
    if (description) {
      meta.content = description
      return
    }
    const paragraph = Array.from(document.querySelectorAll<HTMLParagraphElement>(".prose p"))
      .find((p) => p.textContent?.trim())
    meta.content = Array.from(paragraph?.innerText.trim() || title).slice(0, 160).join("")
  }, [title, description, pathname])
}
export function Brand() {
  return (
    <Link className="brand" to={paths.home} aria-label={`${site.title} 首页`}>
      <img src="/favicon.svg" width="39" height="39" alt="" />
      <span className="brand-name">{site.title}</span>
    </Link>
  )
}
export function Loading() {
  return (
    <div className="notice" role="status">
      正在翻开手记…
    </div>
  )
}
export function Empty({
  children = "还没有已发布的手记。",
  filtered = false,
}: {
  children?: React.ReactNode
  filtered?: boolean
}) {
  const Icon = filtered ? SearchX : BookOpen
  return (
    <div className="empty">
      <Icon size={24} aria-hidden="true" />
      <p>{children}</p>
    </div>
  )
}
export function Failure({
  error,
  retry,
}: {
  error: Error
  retry?: () => void
}) {
  return (
    <div className="notice error" role="alert">
      <p>{error.message}</p>
      {retry && (
        <Button variant="outline" onClick={retry}>
          重试
        </Button>
      )}
    </div>
  )
}
export function Pager({
  page,
  pages,
  label,
  onChange,
}: {
  page: number
  pages: number
  label: string
  onChange: (page: number) => void
}) {
  if (pages <= 1) return null
  return (
    <nav className="pager" aria-label={label}>
      <Button
        variant="outline"
        disabled={page === 1}
        onClick={() => onChange(page - 1)}
      >
        <ChevronLeft /> 上一页
      </Button>
      <span>
        {page} / {pages}
      </span>
      <Button
        variant="outline"
        disabled={page === pages}
        onClick={() => onChange(page + 1)}
      >
        下一页 <ChevronRight />
      </Button>
    </nav>
  )
}
export function Category({ value }: { value: string }) {
  const { data } = useCategories()
  const tone = data?.find((c) => c.name === value)?.tone
  return (
    <span className={`category tone-${tone ?? "forest"}`}>
      <i aria-hidden="true" />
      {value}
    </span>
  )
}
export function Filters({
  value,
  onChange,
}: {
  value: string
  onChange: (next: string) => void
}) {
  const { data, error, refresh } = useCategories()
  return (
    <div className="filters" role="group" aria-label="按分类筛选">
      {[{ name: "" }, ...(data ?? [])].map((c) => (
        <button
          key={c.name}
          type="button"
          aria-pressed={value === c.name}
          onClick={() => onChange(c.name)}
        >
          {!c.name && <Layers size={14} />} {c.name || "全部"}
        </button>
      ))}
      {error && (
        <button type="button" onClick={refresh}>
          重新加载分类
        </button>
      )}
    </div>
  )
}
export function PostCard({ post }: { post: Summary }) {
  return (
    <article className="post-card">
      <Link to={paths.post(post.id)}>
        <div className="card-photo">
          <img
            src={post.cover}
            width="900"
            height="500"
            loading="lazy"
            decoding="async"
            alt={photoInfo(post.cover)?.alt ?? ""}
          />
        </div>
        <div className="card-meta">
          <Category value={post.category} />
          <time dateTime={new Date(post.publishedAt!).toISOString()}>
            {dateLabel(post.publishedAt)}
          </time>
        </div>
        <h3>{post.title}</h3>
        {post.excerpt && <p>{post.excerpt}</p>}
      </Link>
    </article>
  )
}
export function AiPercentage({ value }: { value?: number }) {
  if (value == null) return null
  return (
    <label className="ai-percentage" title="由作者标注">
      AI 占比
      <meter min={0} max={100} value={value} aria-valuetext={`${value}%`} />
      <span aria-hidden="true">{value}%</span>
    </label>
  )
}
export function ArticleMeta({
  date,
  minutes,
  aiPercentage,
}: {
  date: number | null
  minutes: number
  aiPercentage?: number
}) {
  return (
    <span className="meta-pair">
      {date !== null && (
        <span>
          <CalendarDays />
          {dateLabel(date)}
        </span>
      )}
      <span>
        <Clock3 />
        {minutes} 分钟阅读
      </span>
      <AiPercentage value={aiPercentage} />
    </span>
  )
}
export function PhotoPrint({ post }: { post?: Summary }) {
  const cover = post?.cover ?? defaults.cover
  const info = photoInfo(cover)
  const photo = (
    <img
      className="print-image"
      src={cover}
      width="1440"
      height="800"
      fetchPriority="high"
      alt={info?.alt ?? post?.title ?? ""}
    />
  )
  return (
    <figure className="photo-print">
      <div className="print-tape" aria-hidden="true"></div>
      {post ? (
        <Link to={paths.post(post.id)} tabIndex={-1} aria-label={post.title}>
          {photo}
        </Link>
      ) : (
        photo
      )}
      <figcaption>
        <span>
          <Camera size={14} />
          {info?.caption ?? post?.category}
        </span>
        {post && <time>{dateLabel(post.publishedAt)}</time>}
      </figcaption>
    </figure>
  )
}
export function ReadButton({ id }: { id: string }) {
  return (
    <Button asChild className="read-button">
      <Link to={paths.post(id)}>
        <BookOpen />
        阅读文章
      </Link>
    </Button>
  )
}
