import { readdir, readFile, writeFile } from "node:fs/promises"
import { join } from "node:path"
import { fileURLToPath } from "node:url"
import { brotliCompress, gzip } from "node:zlib"
import { promisify } from "node:util"

const directory = fileURLToPath(new URL("../dist/assets/", import.meta.url))
const brotli = promisify(brotliCompress)
const gz = promisify(gzip)
// 在 Vite 完成动态导入映射替换后压缩最终文件，确保原文、Brotli 和 gzip 具有相同内容。
for (const name of await readdir(directory)) {
  if (!/\.(css|js)$/.test(name)) continue
  const path = join(directory, name)
  const data = await readFile(path)
  const [br, compressed] = await Promise.all([brotli(data), gz(data)])
  await Promise.all([
    writeFile(path + ".br", br),
    writeFile(path + ".gz", compressed),
  ])
}
