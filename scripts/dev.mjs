import { spawn } from "node:child_process"
import { readFileSync } from "node:fs"

const { host, publicHost, webPort, apiPort } = JSON.parse(
  readFileSync(new URL("../shared/dev.json", import.meta.url)),
)
const origin = `http://${publicHost}:${webPort}`
// 开发时由 Vite 同源代理 API，浏览器的 Cookie 和来源校验与正式部署保持一致。
const processes = [
  spawn("cargo", ["run", "--locked"], {
    stdio: "inherit",
    env: {
      ...process.env,
      BLOG_BIND: `${host}:${apiPort}`,
      BLOG_ORIGIN: origin,
    },
  }),
  spawn(process.execPath, ["node_modules/vite/bin/vite.js"], {
    stdio: "inherit",
  }),
]
let stopping = false
function stop(code) {
  if (stopping) return
  stopping = true
  process.exitCode = code
  for (const child of processes)
    if (child.exitCode === null) child.kill("SIGTERM")
}
for (const child of processes) {
  child.on("error", (error) => {
    console.error(error.message)
    stop(1)
  })
  child.on("exit", (code) => stop(code ?? 0))
}
process.once("SIGINT", () => stop(0))
process.once("SIGTERM", () => stop(0))
