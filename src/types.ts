export type Tier = 'base' | 'plus'
export type AppState = 'running' | 'stopped' | 'error'
export type Arch = 'amd64' | 'arm64'

export interface PortDef {
  name: string
  container: number
  host: number
  protocol: 'http' | 'tcp' | 'udp'
  path?: string
}

export interface EnvDef {
  key: string
  label: string
  value: string
  secret?: boolean
  /** 官方要求必填；为空时禁止安装 */
  required?: boolean
  /** 该参数是文件：安装时选择本地文件并上传到 uploadPath */
  file?: boolean
  uploadPath?: string
  /** 上传文件大小上限（KB），默认 1024 */
  fileMaxKb?: number
  /** 允许的扩展名提示，如 ".jsonl,.json" */
  accept?: string
  /** 需要客户端生成的值，目前支持 base64-32 */
  generate?: string
}

/** 模板定义：来自云端仓库，客户端只读 */
export interface AppDef {
  key: string
  name: string
  category: string
  summary: string
  tier: Tier
  version: string
  arch: Arch[]
  ports: PortDef[]
  env: EnvDef[]
  requirements: { memMb: number; diskGb: number }
  iconText: string
  /** 模板官方图标 URL（仓库 /icons/<key>.png）；加载失败回退首字母 */
  icon?: string
  /** 热度分（0-100，服务端按 stars/活跃度/官网/维护综合计算，每周更新） */
  score?: number
  /** 多容器模板：包含哪些容器、各自端口 */
  containers?: { name: string; image: string; ports: { host: number; container: number }[] }[]
  /** 社区导入的模板：未验证时标记「社区模板」 */
  verified?: boolean
  origin?: 'curated' | 'community'
  color: string
  /** 来自仓库的模板自带部署配方；没有时回落到内置 recipes.ts */
  recipe?: import('@/data/recipes').Recipe
}

/** 已部署实例：状态以 NAS 上的真实容器为准 */
export interface Instance {
  id: string
  appKey: string
  name: string
  state: AppState
  hostPort: number
  path: string
  memMb: number
  cpu: number
  uptime: string
  version: string
  /** 有值且与 version 不同，表示仓库里有新版本 */
  latestVersion?: string
  url: string
}

export type TaskStatus = 'running' | 'success' | 'error'

export interface Task {
  id: string
  title: string
  subtitle?: string
  status: TaskStatus
  progress: number
  logs: string[]
  startedAt: number
  /** 失败时给出的下一步动作 */
  nextAction?: string
  /** 是否已在任务中心看过（未看过才在顶栏显示角标） */
  read?: boolean
}

export interface TunnelChannel {
  id: string
  appName: string
  mode: 'tcp' | 'http'
  localPort: number
  remotePort?: number
  domain?: string
  status: 'online' | 'offline'
}

/** 备份：配置快照 / 数据卷 / 全量 */
export interface BackupRecord {
  id: string
  name: string
  kind: 'config' | 'data' | 'full'
  size: string
  createdAt: string
  contents: string[]
  status: 'ok' | 'failed'
  /** 真实备份在 NAS 上的绝对路径（有值即为真实备份） */
  file?: string
  /** 归属应用 */
  appKey?: string
}

export interface NasConn {
  ip: string
  sshPort: number
  user: string
  /** 只放在内存里，不落盘（真实实现可用 Windows DPAPI 加密保存） */
  password: string
  dataRoot: string
}

export interface ProbeResult {
  ok: boolean
  os: string
  arch: Arch
  dockerVersion: string
  compose: 'v2' | 'v1' | 'none'
  sudo: boolean
  storageVolumes: { path: string; freeGb: number; totalGb: number }[]
  usedPorts: number[]
  hasDri: boolean
  cpu: string
  memGb: number
}
