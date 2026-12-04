import { useState } from "react"
import { Link, useParams } from "react-router"
import { Archive, ChevronLeft, MapPin } from "lucide-react"
import {
  ArticleMeta,
  Category,
  Failure,
  Loading,
  useTitle,
} from "@/components/common"
import { RichBody } from "@/components/RichBody"
import { ArticleImage } from "@/components/ArticleImage"
import { ApiError, type Detail, useResource } from "@/lib/api"
import { Button } from "@/components/ui/button"
import { endpoints, paths, photoInfo } from "@/lib/site"
export function ReadingPage() {
  const { id = "" } = useParams()
  const [revision, refresh] = useState(0)
  const { data, error } = useResource<Detail>(
    endpoints.publicPost(id),
    revision,
  )
  const missing = error instanceof ApiError && error.status === 404
  useTitle(missing ? "手记未找到" : (data?.article.title ?? "阅读手记"), data?.article.excerpt)
  if (missing)
    return (
      <section className="wrap document-page page-head">
        <h1>找不到这篇手记</h1>
        <p>这篇手记尚未发布，或已移除。</p>
        <Button asChild>
          <Link to={paths.home}>返回首页</Link>
        </Button>
      </section>
    )
  if (error)
    return (
      <div className="wrap document-page">
        <Link className="back-link" to={paths.archive}>
          <ChevronLeft />
          文章归档
        </Link>
        <Failure error={error} retry={() => refresh((n) => n + 1)} />
      </div>
    )
  if (!data) return <Loading />
  const { article } = data
  const info = photoInfo(article.cover)
  return (
    <article className="reader document-page">
      <Link className="back-link" to={paths.archive}>
        <ChevronLeft />
        文章归档
      </Link>
      <header className="reader-head">
        <Category value={article.category} />
        <h1>{article.title}</h1>
        {article.excerpt && <p>{article.excerpt}</p>}
        <ArticleMeta
          date={data.publishedAt}
          minutes={data.minutes}
          aiPercentage={article.aiPercentage}
        />
      </header>
      <figure className="reader-cover">
        <ArticleImage
          src={article.cover}
          width="1200"
          height="650"
          alt={info?.alt ?? article.title}
        />
        {info && (
          <figcaption>
            <MapPin size={13} />
            {info.caption}
          </figcaption>
        )}
      </figure>
      <RichBody body={article.body} />
      <div className="reader-end">
        <Link to={paths.archive}>
          <Archive size={16} />
          继续翻阅手记
        </Link>
      </div>
    </article>
  )
}
