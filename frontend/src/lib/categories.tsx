import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useState,
  type ReactNode,
} from "react"
import { useResource } from "./api"
import { endpoints } from "./site"

export type ArticleCategory = { id: number; name: string; tone: string }
type CategoryList = {
  data?: ArticleCategory[]
  error?: Error
  refresh: () => void
}
const CategoryContext = createContext<CategoryList | null>(null)

export function CategoryProvider({ children }: { children: ReactNode }) {
  const [revision, setRevision] = useState(0)
  const result = useResource<ArticleCategory[]>(endpoints.categories, revision)
  const refresh = useCallback(() => setRevision((v) => v + 1), [])
  useEffect(() => {
    const onVisible = () => {
      if (document.visibilityState === "visible") refresh()
    }
    document.addEventListener("visibilitychange", onVisible)
    return () => document.removeEventListener("visibilitychange", onVisible)
  }, [refresh])
  return (
    <CategoryContext.Provider value={{ ...result, refresh }}>
      {children}
    </CategoryContext.Provider>
  )
}

export function useCategories() {
  const context = useContext(CategoryContext)
  if (!context) throw new Error("CategoryProvider is required")
  return context
}
