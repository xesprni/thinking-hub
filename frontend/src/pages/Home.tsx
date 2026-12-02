import { useState } from "react"
import { Link } from "react-router"
import { Archive, ArrowRight, Bookmark, Clock3 } from "lucide-react"
import { Button } from "@/components/ui/button"
import {
  Empty,
  Failure,
  Filters,
  Loading,
  PhotoPrint,
  PostCard,
  ReadButton,
  useTitle,
} from "@/components/common"
import { type Page, type Summary, useResource } from "@/lib/api"
import { endpoints, paths, site, view } from "@/lib/site"
function Featured({ post }: { post: Summary }) {
  const comma = post.title.indexOf("，")
  const title =
    comma > 0 && comma < 9 ? (
      <>
        <span>{post.title.slice(0, comma + 1)}</span>
        <span>{post.title.slice(comma + 1)}</span>
      </>
    ) : (
      post.title
    )
  return (
    <section
      className="feature"
      data-featured={post.featured}
      aria-labelledby="lead-label"
    >
      <div className="wrap feature-grid">
        <div className="feature-copy">
          <div className="feature-label">
            <strong id="lead-label">
              {post.featured ? (
                <Bookmark size={15} fill="currentColor" aria-hidden="true" />
              ) : (
                <Clock3 size={15} aria-hidden="true" />
              )}
              {post.featured ? "精选手记" : "最新发布"}
            </strong>
            <i aria-hidden="true" />
            <span>{post.category}</span>
          </div>
          <h1 className={post.title.length > 24 ? "long-title" : ""}>
            {title}
          </h1>
          {post.excerpt && <p className="feature-intro">{post.excerpt}</p>}
          <div className="feature-actions">
            <ReadButton id={post.id} />
            <span className="read-time">
              <Clock3 />
              {post.minutes} 分钟阅读
            </span>
          </div>
        </div>
        <div className="feature-art">
          <PhotoPrint post={post} />
        </div>
      </div>
    </section>
  )
}

export function Home() {
  useTitle()
  const [category, setCategory] = useState("")
  const [revision, refresh] = useState(0)
  const home = useResource<Page>(
    endpoints.browse({ limit: view.homeCount, includeFeatured: true }),
    revision,
  )
  const filtered = useResource<Page>(
    category ? endpoints.browse({ limit: view.homeCount, category }) : null,
    revision,
  )
  const latest = category ? filtered : home
  if (home.error)
    return <Failure error={home.error} retry={() => refresh((n) => n + 1)} />
  if (!home.data)
    return (
      <div className="wrap page-load">
        <Loading />
      </div>
    )
  if (!home.data.total)
    return (
      <section className="feature home-intro">
        <div className="wrap feature-grid">
          <div className="feature-copy">
            <h1>{site.title}</h1>
            <p className="feature-intro">{site.description}</p>
            <p className="publication-status">还没有已发布的手记。</p>
            <Button asChild className="read-button">
              <Link to={paths.about}>
                关于本站 <ArrowRight />
              </Link>
            </Button>
          </div>
          <div className="feature-art">
            <PhotoPrint />
          </div>
        </div>
      </section>
    )
  return (
    <>
      {home.data.featured && <Featured post={home.data.featured} />}
      <section className="wrap latest" aria-labelledby="latest-heading">
        <div className="section-heading">
          <div className="heading-group">
            <span className="heading-dash" aria-hidden="true" />
            <h2 id="latest-heading">最新手记</h2>
          </div>
          <Link className="archive-link" to={paths.archive}>
            <Archive size={16} />
            浏览归档
          </Link>
        </div>
        <Filters value={category} onChange={setCategory} />
        {latest.error ? (
          <Failure error={latest.error} retry={() => refresh((n) => n + 1)} />
        ) : !latest.data ? (
          <Loading />
        ) : latest.data.posts.length ? (
          <div className="posts-grid">
            {latest.data.posts.map((p) => (
              <PostCard key={p.id} post={p} />
            ))}
          </div>
        ) : (
          <Empty filtered>这个分类还没有已发布的手记。</Empty>
        )}
      </section>
    </>
  )
}
