// vite build 的包装脚本：
// 本机 esbuild 在系统 Temp 目录里删临时文件会被拒（Access denied），
// 所以把 TMP/TEMP 指到工作区内的 .tmp 再调 vite。
import { spawnSync } from 'node:child_process'
import { mkdirSync } from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..')
const tmp = path.join(root, '.tmp')
mkdirSync(tmp, { recursive: true })

const viteBin = path.join(root, 'node_modules', 'vite', 'bin', 'vite.js')
const res = spawnSync(process.execPath, [viteBin, 'build'], {
  cwd: root,
  stdio: 'inherit',
  env: { ...process.env, TMP: tmp, TEMP: tmp, TMPDIR: tmp },
})
if (res.error) {
  console.error('启动 vite 失败：', res.error.message)
  process.exit(1)
}
process.exit(res.status ?? 1)
