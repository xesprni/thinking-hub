import journal from "@shared/journal.json"

export const { site, covers, defaults, limits } = journal
export const view = {
  homeCount: limits.homeCount,
  searchCount: 6,
  searchDelay: 180,
  saveDelay: 1100,
  uploadTypes: "image/jpeg,image/png,image/webp",
} as const

export const paths = {
  home: "/",
  archive: "/archive",
  guestbook: "/guestbook",
  about: "/about",
  admin: "/admin",
  adminSetup: "/admin/setup",
  adminAbout: "/admin/about",
  adminCategories: "/admin/categories",
  adminGuestbook: "/admin/guestbook",
  post: (id: string) => `/posts/${encodeURIComponent(id)}`,
  write: (id: string) => `/admin/write/${encodeURIComponent(id)}`,
}
const posts = "/api/posts"
const admin = "/api/admin"
export const endpoints = {
  about: "/api/about",
  categories: "/api/categories",
  guestbook: "/api/guestbook",
  adminMessage: (id: number) => `${admin}/guestbook/${id}`,
  adminCategories: `${admin}/categories`,
  adminCategory: (id: number) => `${admin}/categories/${id}`,
  adminAbout: `${admin}/about`,
  browse(options: Record<string, string | number | boolean> = {}) {
    const query = new URLSearchParams()
    Object.entries(options).forEach(([key, value]) => {
      if (value !== "") query.set(key, String(value))
    })
    return `${posts}?${query}`
  },
  publicPost: (id: string) => `${posts}/${encodeURIComponent(id)}`,
  session: `${admin}/session`,
  passkey: {
    setupOptions: `${admin}/passkey/setup/options`,
    setupVerify: `${admin}/passkey/setup/verify`,
    loginOptions: `${admin}/passkey/login/options`,
    loginVerify: `${admin}/passkey/login/verify`,
  },
  adminPosts: `${admin}/posts`,
  media: `${admin}/media`,
  draft: (id: string) => `${admin}/posts/${encodeURIComponent(id)}`,
  action: (id: string, name: "feature" | "unpublish") =>
    `${admin}/posts/${encodeURIComponent(id)}/${name}`,
}
const dateFormatter = new Intl.DateTimeFormat(site.locale, {
  year: "numeric",
  month: "2-digit",
  day: "2-digit",
  timeZone: site.timeZone,
})
export function dateLabel(date: number | null) {
  return date === null ? "" : dateFormatter.format(date).replaceAll("/", ".")
}
export const photoInfo = (src: string) =>
  covers.find((cover) => cover.src === src)
export function safeLink(href: unknown): href is string {
  if (typeof href !== "string") return false
  try {
    const url = new URL(href)
    return (
      ["http:", "https:"].includes(url.protocol) &&
      !url.username &&
      !url.password
    )
  } catch {
    return false
  }
}
