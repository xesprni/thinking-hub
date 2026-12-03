import { useEffect, useRef, useState } from "react"
import { Link, useLocation } from "react-router"
import { Archive } from "lucide-react"
import { Button } from "@/components/ui/button"
import { Failure, Loading, useTitle } from "@/components/common"
import { RichBody } from "@/components/RichBody"
import { ArticleImage } from "@/components/ArticleImage"
import { useResource, type PageContent } from "@/lib/api"
import { covers, endpoints, paths, photoInfo, site } from "@/lib/site"
export function AboutPage() {
  const [revision, refresh] = useState(0)
  const { data, error } = useResource<PageContent>(endpoints.about, revision)
  useTitle(
    data?.title && data.title !== `关于 ${site.title}` ? data.title : "关于",
  )
  if (error)
    return <Failure error={error} retry={() => refresh((n) => n + 1)} />
  return data ? (
    <div className="wrap document-page">
      <AboutContent page={data} />
    </div>
  ) : (
    <Loading />
  )
}

function PhotoCredits() {
  const { hash } = useLocation()
  const details = useRef<HTMLDetailsElement>(null)
  useEffect(() => {
    if (hash === "#photo-credits" && details.current) {
      details.current.open = true
      details.current.scrollIntoView()
    }
  }, [hash])
  return (
    <details className="photo-credits" id="photo-credits" ref={details}>
      <summary>照片来源</summary>
      <ul>
        {covers.map((photo) => (
          <li key={photo.src}>
            <a href={photo.source}>{photo.caption}</a>
            <span>{photo.photographer}</span>
          </li>
        ))}
      </ul>
      <a href="https://www.pexels.com/license/">Pexels 摄影许可</a>
    </details>
  )
}

// 阅读页和写作预览采用同一排版，只有公开页面展示站点导航和图库署名。
export function AboutContent({
  page,
  preview = false,
}: {
  page: PageContent
  preview?: boolean
}) {
  return (
    <div className="about">
      <div className="about-photo">
        <ArticleImage
          src={page.cover}
          alt={photoInfo(page.cover)?.alt ?? ""}
          width="900"
          height="600"
        />
      </div>
      <div className="about-copy">
        <h1>{page.title || "无标题草稿"}</h1>
        {page.excerpt && <p>{page.excerpt}</p>}
        <RichBody body={page.body} />
        {!preview && (
          <>
            <Button asChild>
              <Link to={paths.archive}>
                <Archive />
                翻阅归档
              </Link>
            </Button>
            <PhotoCredits />
          </>
        )}
      </div>
    </div>
  )
}
export function MissingPage() {
  useTitle("页面未找到")
  return (
    <div className="wrap document-page page-head">
      <h1>这一页走丢了</h1>
      <p>可以从文章归档继续阅读。</p>
      <Button asChild>
        <Link to={paths.archive}>文章归档</Link>
      </Button>
    </div>
  )
}
