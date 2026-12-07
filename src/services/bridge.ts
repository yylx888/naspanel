/**
 * 与 NAS / 云端交互的唯一出口。
 *
 * - 浏览器里跑（npm run dev）：走本地模拟，方便调 UI
 * - Tauri 里跑：走 Rust 命令（SSH 直连 NAS，docker 操作在 NAS 上执行）
 */
import type { AppDef, Arch, NasConn, ProbeResult } from '@/types'
import { RECIPES } from '@/data/recipes'

export const isDesktop = (): boolean =>
  typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window

const wait = (ms: number) => new Promise((r) => setTimeout(r, ms))

async function invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  const { invoke: call } = await import('@tauri-apps/api/core')
  return call<T>(cmd, args)
}

const toArch = (a: string): Arch => (a.includes('aarch64') || a.includes('arm') ? 'arm64' : 'amd64')

/** 把 Rust 侧探测脚本的原始 JSON 归一化成前端结构 */
function normalizeProbe(raw: string): ProbeResult {
  const j = JSON.parse(raw) as Record<string, any>
  const memGb = Math.round(Number(j.memKb ?? 0) / 1048576)
  return {
    ok: true,
    os: String(j.os ?? '未知系统').trim(),
    arch: toArch(String(j.arch ?? '')),
    dockerVersion: String(j.dockerVersion ?? '') || '未安装',
    compose: (j.compose === 'v2' || j.compose === 'v1' ? j.compose : 'none') as ProbeResult['compose'],
    sudo: true,
    cpu: String(j.cpu ?? '').trim() || '未知',
    memGb,
    hasDri: Boolean(j.hasDri),
    usedPorts: Array.isArray(j.usedPorts) ? (j.usedPorts as number[]) : [],
    storageVolumes: Array.isArray(j.volumes) && j.volumes.length
      ? (j.volumes as ProbeResult['storageVolumes'])
      : [{ path: '/data/docker', freeGb: 0, totalGb: 0 }],
  }
}

/** 测试连接：真实实现跑一条复合 shell 把结果回成 JSON */
export async function probeNas(conn: NasConn): Promise<ProbeResult> {
  if (conn.ip && isDesktop()) {
    const raw = await invoke<string>('probe_nas', { conn })
    return normalizeProbe(raw)
  }

  await wait(900)
  if (!conn.ip) throw new Error('请填写 NAS 地址')
  return {
    ok: true,
    os: 'ZOS 4.2（极空间）',
    arch: 'amd64',
    dockerVersion: '24.0.7',
    compose: 'v2',
    sudo: true,
    cpu: 'Intel N305（8 核）',
    memGb: 16,
    hasDri: true,
    usedPorts: [22, 10000, 8080, 8096],
    storageVolumes: [
      { path: '/tmp/zfsv3/sata11/15149640098a/data/docker', freeGb: 1832, totalGb: 3726 },
      { path: '/tmp/zfsv3/sata1/15149640098a/data/docker', freeGb: 412, totalGb: 931 },
    ],
  }
}

/* ------------------------------------------------------------------ */
/* 部署规格（与 Rust 侧 spec.rs 的 DeploySpec 一一对应）                */
/* ------------------------------------------------------------------ */

export interface PackagePort {
  host: number
  container: number
  protocol: string
}
export interface PackageVolume {
  source: string
  target: string
  mode: string
}
export interface PackageHealth {
  path: string
  port: number
  startPeriod: number
  /** 健康检查协议，默认 http；https 时跳过证书校验 */
  scheme?: string
}
export interface PackageService {
  name: string
  containerName: string
  image: string
  ports: PackagePort[]
  volumes: PackageVolume[]
  env: Record<string, string>
  health?: PackageHealth
  dependsOn: string[]
  /** 以指定用户运行（如 "0:0"），留空用镜像默认 */
  user?: string
  /** 覆盖镜像 CMD */
  command?: string[]
}

export interface PackageSpec {
  appKey: string
  name: string
  project: string
  instance: string
  dataDir: string
  composeMode: string
  createDirs: string[]
  services: PackageService[]
  primaryContainer: string
  configs: { path: string; content: string }[]
  composeTemplate: string
  substitutions: Record<string, string>
  mirror: boolean
}

export interface RemoteContainer {
  id: string
  name: string
  image: string
  state: string
  status: string
  ports: string
  project: string
  managed: boolean
  appKey: string
}

export interface ExecOut {
  code: number
  output: string
}

/**
 * 把「模板 + 用户选择」拼成部署规格（单容器或多容器）。
 * 返回 error 表示这个模板当前装不了。
 */
export function buildSpec(
  app: AppDef,
  opts: {
    hostPort: number
    dataRoot: string
    env: Record<string, string>
    composeMode: string
    files?: { path: string; content: string }[]
    mirror?: boolean
  },
): { spec?: PackageSpec; error?: string } {
  const recipe = app.recipe ?? RECIPES[app.key]
  if (!recipe) return { error: `模板 ${app.name} 缺少部署配方，暂不能安装` }

  const root = opts.dataRoot.replace(/\/+$/, '')
  const dataDir = `${root}/${app.key}`
  const env: Record<string, string> = { ...opts.env }
  // auto 的密钥统一生成一次，多服务之间共享（数据库密码要和 server 一致）
  const secret = randomPassword()
  for (const [k, v] of Object.entries(env)) {
    if (v === 'auto') env[k] = secret
  }
  const resolve = (v: string) => v.replace(/\$([A-Z_][A-Z0-9_]*)/g, (_, k: string) => env[k] ?? '')
  const volume = (sub: string, target: string, mode: 'rw' | 'ro' = 'rw'): PackageVolume => ({
    // 以 / 开头的是宿主绝对路径（如 docker.sock），不拼数据根目录
    source: sub.startsWith('/') ? sub : `${root}/${sub}`,
    target,
    mode,
  })
  const health = (
    h: { path?: string; port: number; startPeriod?: number; scheme?: string } | undefined,
  ): PackageHealth | undefined =>
    h
      ? { path: h.path ?? '', port: h.port, startPeriod: h.startPeriod ?? 60, scheme: h.scheme ?? '' }
      : undefined

  let services: PackageService[]
  let primaryContainer: string

  if (recipe.services?.length) {
    const primaryName = recipe.primaryService ?? recipe.services[0].name
    services = recipe.services.map((s) => {
      const isPrimary = s.name === primaryName
      const ports = (s.ports ?? []).map((p, i) => ({
        host: isPrimary && i === 0 ? opts.hostPort : p.host,
        container: p.container,
        protocol: p.protocol ?? 'tcp',
      }))
      return {
        name: s.name,
        containerName: `naspanel-${app.key}-${s.short}`,
        image: s.image,
        ports,
        volumes: (s.volumes ?? []).map((v) => volume(v.sub, v.target, v.mode)),
        env: Object.fromEntries(Object.entries(s.env ?? {}).map(([k, v]) => [k, resolve(v)])),
        health: health(s.health),
        dependsOn: s.dependsOn ?? [],
        user: s.user ?? '',
        ...(s.command && s.command.length ? { command: s.command } : {}), 
      }
    })
    primaryContainer = `naspanel-${app.key}-${
      recipe.services.find((s) => s.name === primaryName)?.short ?? recipe.services[0].short
    }`
  } else {
    const primary = app.ports[0]
    const svcName = app.key
    primaryContainer = `naspanel-${app.key}`
    services = [
      {
        name: svcName,
        containerName: primaryContainer,
        image: recipe.image,
        ports: app.ports.map((p, i) => ({
          host: i === 0 ? opts.hostPort : p.host,
          container: p.container,
          protocol: p.protocol,
        })),
        volumes: (recipe.volumes ?? [{ sub: app.key, target: '/config' }]).map((v) =>
          volume(v.sub, v.target, v.mode),
        ),
        env,
        health: health(recipe.health ?? { port: primary?.container ?? 80 }),
        dependsOn: [],
      },
    ]
  }

  const createDirs = Array.from(
    new Set([dataDir, ...services.flatMap((s) => s.volumes.map((v) => v.source))]),
  )

  return {
    spec: {
      appKey: app.key,
      name: app.name,
      project: `naspanel-${app.key}`,
      instance: '1',
      dataDir,
      composeMode: opts.composeMode || 'v2',
      createDirs,
      services,
      primaryContainer,
      configs: [...(recipe.configs ?? []), ...(opts.files ?? [])],
      composeTemplate: (recipe.compose ?? '').replaceAll('{{HOST_PORT}}', String(opts.hostPort)),
      substitutions: { ...env },
      mirror: opts.mirror === true, 
    },
  }
}

/** 生成口令：够用即可，不引第三方库 */
function randomPassword(): string {
  const chars = 'abcdefghijkmnpqrstuvwxyzABCDEFGHJKLMNPQRSTUVWXYZ23456789'
  const buf = new Uint8Array(24)
  crypto.getRandomValues(buf)
  return Array.from(buf, (b) => chars[b % chars.length]).join('')
}

/* ------------------------------------------------------------------ */
/* 真实操作（仅桌面端）                                                */
/* ------------------------------------------------------------------ */

function requireDesktop(what: string): void {
  if (!isDesktop()) throw new Error(`${what}需要在桌面端运行（浏览器里是模拟数据）`)
}

export async function listContainers(conn: NasConn): Promise<RemoteContainer[]> {
  requireDesktop('读取容器列表')
  return invoke('list_containers', { conn })
}

export async function deployApp(conn: NasConn, spec: PackageSpec, taskId: string): Promise<ExecOut> {
  requireDesktop('部署')
  return invoke('deploy_app', { conn, spec, taskId })
}

/** 订阅部署过程的实时输出（docker pull 进度等） */
export async function listenDeployProgress(
  taskId: string,
  onLine: (line: string) => void,
): Promise<() => void> {
  if (!isDesktop()) return () => {}
  const { listen } = await import('@tauri-apps/api/event')
  const un = await listen<string>(`deploy://${taskId}`, (e) => onLine(e.payload))
  return un
}

export interface PortReport {
  listening: number[]
  dockerPorts: number[]
}

/** 端口预检：宿主监听 + docker 已发布 */
export async function checkPorts(conn: NasConn): Promise<PortReport> {
  requireDesktop('端口预检')
  return invoke('check_ports', { conn })
}

export async function containerAction(conn: NasConn, container: string, action: string): Promise<ExecOut> {
  requireDesktop('容器操作')
  return invoke('container_action', { conn, container, action })
}

export async function containerLogs(conn: NasConn, container: string, tail = 200): Promise<string> {
  requireDesktop('读取日志')
  return invoke('container_logs', { conn, container, tail })
}

export async function removeApp(conn: NasConn, spec: PackageSpec, keepData: boolean): Promise<ExecOut> {
  requireDesktop('卸载')
  return invoke('remove_app', { conn, spec, keepData })
}

export async function updateApp(conn: NasConn, spec: PackageSpec): Promise<ExecOut> {
  requireDesktop('更新')
  return invoke('update_app', { conn, spec })
}

/** 普通命令（读操作），保留给后续扩展 */
export async function sshExec(conn: NasConn, cmd: string): Promise<ExecOut> {
  if (isDesktop()) return invoke('ssh_exec', { conn, cmd })
  await wait(300)
  return { code: 0, output: '' }
}

/** 需要 root 的命令 */
export async function sshSudo(conn: NasConn, cmd: string): Promise<ExecOut> {
  if (isDesktop()) return invoke('ssh_sudo', { conn, cmd })
  await wait(300)
  return { code: 0, output: '' }
}

/** 用系统默认浏览器打开（避免内嵌 WebView 的登录态与证书问题） */
export async function openExternal(url: string): Promise<void> {
  if (isDesktop()) {
    const { openUrl } = await import('@tauri-apps/plugin-opener')
    await openUrl(url)
    return
  }
  window.open(url, '_blank', 'noopener')
}

/** 在应用内的 WebView 窗口打开网页：不依赖系统浏览器，避开单实例/权限弹窗 */
export async function openPageWindow(url: string, title = 'NasPanel'): Promise<void> {
  if (!isDesktop()) {
    window.open(url, '_blank', 'noopener')
    return
  }
  return invoke('open_page_window', { url, title })
}

/* ------------------------------------------------------------------ */
/* 备份 / 恢复 / 迁移                                                  */
/* ------------------------------------------------------------------ */

export interface BackupSpec {
  appKey: string
  dataDir: string
  backupDir: string
  container: string
  project?: string
}

export interface BackupEntry {
  file: string
  size: number
  mtime: number
  sha256: string
}

/** 本机设置（NAS 连接、向导状态）：存在用户配置目录 */
export async function loadLocalSettings(): Promise<Record<string, unknown> | null> {
  if (!isDesktop()) return null
  return invoke('load_settings')
}

export async function saveLocalSettings(value: Record<string, unknown>): Promise<void> {
  if (!isDesktop()) return
  await invoke('save_settings', { value })
}

export interface CatalogApp {
  key: string
  kind: string
  name: string
  summary: string
  category: string
  version: string
  tier: string
  score: number
  image: string
  verified: boolean
}

/** 公开目录：未激活也能看全部模板（只含元数据） */
export async function fetchCatalog(): Promise<{ repoVersion: string; apps: CatalogApp[] }> {
  return invoke('catalog')
}

/** 按需下载一个模板的文件（安装前） */
export async function fetchApp(key: string): Promise<RepoApp> {
  return invoke('fetch_app', { key })
}

export async function backupCreate(conn: NasConn, spec: BackupSpec): Promise<BackupEntry> {
  requireDesktop('备份')
  return invoke('backup_create', { conn, spec })
}

export async function backupList(conn: NasConn, backupDir: string): Promise<BackupEntry[]> {
  requireDesktop('读取备份列表')
  return invoke('backup_list', { conn, backupDir })
}

export async function backupRestore(
  conn: NasConn,
  spec: BackupSpec,
  file: string,
): Promise<ExecOut> {
  requireDesktop('恢复备份')
  return invoke('backup_restore', { conn, spec, file })
}

export async function backupDelete(conn: NasConn, file: string): Promise<string> {
  requireDesktop('删除备份')
  return invoke('backup_delete', { conn, file })
}

export async function migrateApp(
  source: NasConn,
  target: NasConn,
  spec: BackupSpec,
  root: string,
): Promise<string> {
  requireDesktop('跨 NAS 迁移')
  return invoke('migrate_app', { source, target, spec, root })
}

export async function backupDownload(
  conn: NasConn,
  remoteFile: string,
  localFile: string,
): Promise<string> {
  requireDesktop('下载备份')
  return invoke('backup_download', { conn, remoteFile, localFile })
}

/* ------------------------------------------------------------------ */
/* 内网穿透（frp）                                                     */
/* ------------------------------------------------------------------ */

export interface FrpChannel {
  name: string
  mode: 'tcp' | 'http' | 'https'
  localPort: number
  localIp?: string
  remotePort?: number
  customDomain?: string
}

export interface FrpTunnelSpec {
  serverAddr: string
  serverPort?: number
  token?: string
  dataDir: string
  image?: string
  channels: FrpChannel[]
}

export async function tunnelApply(conn: NasConn, spec: FrpTunnelSpec): Promise<ExecOut> {
  requireDesktop('部署穿透')
  return invoke('tunnel_apply', { conn, spec })
}

export async function tunnelStatus(conn: NasConn): Promise<string> {
  requireDesktop('查询穿透状态')
  return invoke('tunnel_status', { conn })
}

export async function tunnelRemove(conn: NasConn): Promise<string> {
  requireDesktop('停止穿透')
  return invoke('tunnel_remove', { conn })
}

export async function frpsInstallScript(
  port: number,
  token: string,
  dashboardPort: number,
): Promise<string> {
  requireDesktop('生成 frps 脚本')
  return invoke('frps_install_script', { port, token, dashboardPort })
}


/* ------------------------------------------------------------------ */
/* 授权与云仓库                                                        */
/* ------------------------------------------------------------------ */

export interface LicenseInfo {
  code: string
  machineId: string
  tier: 'base' | 'plus' | string
  entitlements: string[]
  issuedAt: number
  updateUntil: number
  devicesAllowed: number
  token: string
}

export interface RepoSyncReport {
  repoVersion: string
  total: number
  changed: string[]
  downloadedFiles: number
  cacheDir: string
}

export interface RepoItem {
  key: string
  kind: string
  version: string
  tier: string
  file: string
  sha256: string
  size: number
  files: { path: string; sha256: string; size: number }[]
}

export async function licenseInfo(): Promise<LicenseInfo | null> {
  if (!isDesktop()) return null
  return invoke('license_info')
}

export async function licenseActivate(
  conn: NasConn,
  code: string,
  baseUrl?: string,
  email?: string,
): Promise<LicenseInfo> {
  requireDesktop('激活授权')
  return invoke('license_activate', { conn, code, baseUrl: baseUrl ?? null, email: email ?? null })
}

export async function licenseRebind(
  conn: NasConn,
  code: string,
  baseUrl?: string,
): Promise<LicenseInfo> {
  requireDesktop('换绑授权')
  return invoke('license_rebind', { conn, code, baseUrl: baseUrl ?? null })
}

export async function repoSync(baseUrl?: string): Promise<RepoSyncReport> {
  requireDesktop('同步模板')
  return invoke('repo_sync', { baseUrl: baseUrl ?? null })
}

export interface RepoAppPort { name: string; container: number; host: number; protocol: string; path: string }
export interface RepoAppVolume { key: string; container: string; mode: string; shared: string }
export interface RepoAppEnv {
  key: string
  label: string
  default: string
  secret: boolean
  generate?: string
}
export interface RepoAppHealth {
  path: string
  port: number
  startPeriod: number
  scheme?: string
}
export interface BundleAppRef {
  appKey: string
  role: string
  order: number
}

export interface RepoBundle {
  key: string
  name: string
  summary: string
  version: string
  tier: 'base' | 'plus'
  apps: BundleAppRef[]
  docs: string
}

/** 已同步到本地的套件（含教程正文） */
export async function repoBundles(): Promise<RepoBundle[]> {
  if (!isDesktop()) return []
  return invoke('repo_bundles')
}

export interface RepoApp {
  key: string
  name: string
  category: string
  summary: string
  version: string
  tier: string
  image: string
  ports: RepoAppPort[]
  volumes: RepoAppVolume[]
  env: RepoAppEnv[]
  health: RepoAppHealth | null
  docs: string
  arch?: string[]
  verified?: boolean
  origin?: string
  score?: number
  /** 服务器下发的多容器部署配方 */
  recipe?: unknown
}

export async function assetBase(): Promise<string> {
  if (!isDesktop()) return ''
  return invoke<string>('asset_base')
}

export async function repoApps(): Promise<RepoApp[]> {
  requireDesktop('读取模板清单')
  return invoke('repo_apps')
}

export interface RepoCheck {
  local: string
  remote: string
  needSync: boolean
}

/** 问服务器仓库有没有更新（只取版本号） */
export async function repoCheck(baseUrl?: string): Promise<RepoCheck> {
  requireDesktop('检查模板更新')
  return invoke('repo_check', { baseUrl: baseUrl ?? null })
}

export async function repoItems(): Promise<RepoItem[]> {
  requireDesktop('读取模板缓存')
  return invoke('repo_items')
}

/* ------------------------------------------------------------------ */
/* 厂商官方 skill（飞牛 fnos-cli / 极空间 zspace-cli）                  */
/* ------------------------------------------------------------------ */

export interface SkillStatus {
  brand: string
  dir: string
  installed: boolean
  entry: string
  /** 预置好的厂商 CLI 路径，null 表示没有随包资产、由厂商启动器自行下载 */
  runtime: string | null
}

export interface SkillVersion {
  brand: string
  installed: string | null
  available: string | null
  source: 'repo' | 'bundled' | 'none'
  needsUpdate: boolean
}

/** 查每个品牌 skill 的本地/可获取版本 */
export async function skillVersions(): Promise<SkillVersion[]> {
  requireDesktop('检查 skill 版本')
  return invoke('skill_versions')
}

export async function skillInstall(brand: string): Promise<SkillStatus> {
  requireDesktop('安装厂商 skill')
  return invoke('skill_install', { brand })
}

export async function skillRun(brand: string, args: string[]): Promise<ExecOut> {
  requireDesktop('运行厂商 skill')
  return invoke('skill_run', { brand, args })
}

/** 取授权链接：极空间是会话模式（CLI 常驻等码），飞牛是无状态 */
export async function skillLoginUrl(
  brand: string,
  host: string,
  port: number,
  profile: string,
): Promise<string> {
  requireDesktop('skill 授权')
  return invoke('skill_login_url', { brand, host, port, profile })
}

export async function skillLoginCode(
  brand: string,
  host: string,
  port: number,
  profile: string,
  code: string,
): Promise<ExecOut> {
  requireDesktop('skill 授权')
  return invoke('skill_login_code', { brand, host, port, profile, code })
}
