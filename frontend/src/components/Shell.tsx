import { Suspense, lazy, useEffect, useRef, useState } from "react"
import { Link, NavLink, Outlet, useLocation } from "react-router"
import { PenLine, Search } from "lucide-react"
import { ThemePicker } from "./ThemePicker"
import { Brand, Loading } from "./common"
import { paths, site } from "@/lib/site"

const SearchDialog = lazy(() =>
  import("./SearchDialog").then((m) => ({ default: m.SearchDialog })),
)
const navigation = [
  [paths.home, "首页"],
  [paths.archive, "文章归档"],
  [paths.guestbook, "留言板"],
  [paths.about, "关于"],
]
export function Shell() {
  const [search, setSearch] = useState(false)
  const searchButton = useRef<HTMLButtonElement>(null)
  const { pathname } = useLocation()
  useEffect(() => {
    window.scrollTo(0, 0)
  }, [pathname])
  useEffect(() => {
    function handleKey(e: KeyboardEvent) {
      if (
        (e.metaKey || e.ctrlKey) &&
        e.key.toLowerCase() === "k" &&
        !e.isComposing
      ) {
        e.preventDefault()
        setSearch((v) => !v)
      }
    }
    window.addEventListener("keydown", handleKey)
    return () => window.removeEventListener("keydown", handleKey)
  }, [])
  return (
    <>
      <a className="skip" href="#main">
        跳到正文
      </a>
      <header className="masthead">
        <div className="wrap mast-inner">
          <Brand />
          <nav aria-label="主导航">
            {navigation.map(([to, label]) => (
              <NavLink end={to === paths.home} key={to} to={to}>
                {label}
              </NavLink>
            ))}
          </nav>
          <div className="mast-actions">
            <button
              type="button"
              aria-label="搜索文章"
              title="搜索文章"
              className="search-trigger"
              ref={searchButton}
              onClick={() => setSearch(true)}
            >
              <Search />
            </button>
            <ThemePicker />
            <NavLink to={paths.admin} className="studio-link">
              <PenLine size={15} />
              <span>写作台</span>
            </NavLink>
          </div>
        </div>
      </header>
      <main id="main">
        <Suspense fallback={<Loading />}>
          <Outlet />
        </Suspense>
      </main>
      <footer className="site-footer">
        <div className="wrap">
          <span>
            © {new Date().getFullYear()} {site.title}
          </span>
          <div>
            <Link to={paths.archive}>文章归档</Link>
            <Link to={paths.guestbook}>留言板</Link>
            <Link to={paths.about}>关于本站</Link>
          </div>
        </div>
      </footer>
      {search && (
        <Suspense fallback={null}>
          <SearchDialog
            open={search}
            onOpenChange={setSearch}
            trigger={searchButton.current}
          />
        </Suspense>
      )}
    </>
  )
}
