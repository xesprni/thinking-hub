import { fileURLToPath, URL } from "node:url"
import { defineConfig, type Plugin } from "vite"
import dev from "./shared/dev.json" with { type: "json" }
import journal from "./shared/journal.json" with { type: "json" }
import react from "@vitejs/plugin-react"
import tailwindcss from "@tailwindcss/vite"

const local = (path: string) => fileURLToPath(new URL(path, import.meta.url))
const apiOrigin = `http://${dev.host}:${dev.apiPort}`
function devPageHead(): Plugin {
  return {
    name: "journal-dev-page-head",
    apply: "serve",
    transformIndexHtml(html) {
      const escape = (s: string) =>
        s
          .replaceAll("&", "&amp;")
          .replaceAll("<", "&lt;")
          .replaceAll('"', "&quot;")
      return html.replace(
        "<!--journal-head-->",
        () => `<title>${escape(journal.site.title)}</title><meta name="description" content="${escape(journal.site.description)}">`,
      )
    },
  }
}
export default defineConfig({
  root: "frontend",
  plugins: [react(), tailwindcss(), devPageHead()],
  resolve: {
    alias: { "@shared": local("./shared"), "@": local("./frontend/src") },
  },
  build: {
    outDir: "../dist",
    emptyOutDir: true,
    target: "safari16.4",
    cssTarget: "safari16.4",
  },
  server: {
    host: dev.host,
    port: dev.webPort,
    strictPort: true,
    fs: {
      allow: [local("./frontend"), local("./shared"), local("./node_modules")],
      deny: [
        ".env",
        ".env.*",
        "*.{crt,pem,key}",
        "**/.git/**",
        "**/data/**",
        "**/*.sqlite*",
      ],
    },
    // 保留浏览器的本机 Host，初始化接口会核对实际访问的来源与连接对端。
    proxy: {
      "/api": { target: apiOrigin, changeOrigin: false },
      "/media": apiOrigin,
      "/images/credits.txt": apiOrigin,
      "/robots.txt": apiOrigin,
      "/sitemap.xml": apiOrigin,
    },
  },
})
