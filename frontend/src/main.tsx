import { lazy } from "react"
import { setNonce } from "get-nonce"
import { createRoot } from "react-dom/client"
import { createBrowserRouter, RouterProvider } from "react-router"
import { Shell } from "./components/Shell"
import { Home } from "./pages/Home"
import { ArchivePage } from "./pages/Archive"
import { ReadingPage } from "./pages/Reading"
import { AboutPage, MissingPage } from "./pages/About"
import { paths } from "./lib/site"
import { CategoryProvider } from "./lib/categories"
import "./styles.css"

const nonce = document.querySelector<HTMLMetaElement>(
  'meta[name="journal-style-nonce"]',
)?.content
if (nonce) setNonce(nonce)

// 路由是加载边界：访客阅读文章时不会下载后台和 ProseMirror。
const Gate = lazy(() =>
  import("./pages/admin/Gate").then((m) => ({ default: m.AdminGate })),
)
const Setup = lazy(() =>
  import("./pages/admin/Setup").then((m) => ({ default: m.SetupPage })),
)
const AdminList = lazy(() =>
  import("./pages/admin/List").then((m) => ({ default: m.AdminList })),
)
const CategoryManager = lazy(() => import("./pages/admin/Categories"))
const Guestbook = lazy(() => import("./pages/Guestbook"))
const GuestbookManager = lazy(() => import("./pages/admin/Guestbook"))
const Workspace = lazy(() => import("./editor/Workspace"))

const router = createBrowserRouter([
  {
    element: <Shell />,
    children: [
      { index: true, element: <Home /> },
      { path: paths.archive, element: <ArchivePage /> },
      { path: paths.guestbook, element: <Guestbook /> },
      { path: paths.about, element: <AboutPage /> },
      { path: "/posts/:id", element: <ReadingPage /> },
      {
        path: paths.admin,
        element: <Gate />,
        children: [
          { index: true, element: <AdminList /> },
          { path: paths.adminSetup, element: <Setup /> },
          { path: paths.adminAbout, element: <Workspace about /> },
          { path: paths.adminCategories, element: <CategoryManager /> },
          { path: paths.adminGuestbook, element: <GuestbookManager /> },
          { path: "write/:id", element: <Workspace /> },
        ],
      },
      { path: "*", element: <MissingPage /> },
    ],
  },
])
createRoot(document.getElementById("root")!).render(
  <CategoryProvider>
    <RouterProvider router={router} />
  </CategoryProvider>,
)
