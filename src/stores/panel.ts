import { defineStore } from 'pinia'
import { ElMessage } from 'element-plus'
import { APPS, BACKUPS, INSTANCES } from '@/data/mock'
import { BRANDS, brandOf, type BrandId } from '@/data/brands'
import { applyTheme, loadTheme, type Theme } from '@/services/theme'
import { catalogToDef, repoAppToDef, snapshotToDef, type CatalogSnapshotApp } from '@/services/catalog'
import catalogSnapshot from '@/data/catalog-snapshot.json'

/** 随包模板目录：未同步仓库时用来展示「一共有多少模板、都是什么」 */
const PREVIEW_CATALOG = (catalogSnapshot as unknown as CatalogSnapshotApp[]).map(snapshotToDef)
import {
  backupCreate,
  backupList,
  backupRestore,
  migrateApp,
  buildSpec,
  checkPorts,
  containerAction,
  containerLogs,
  deployApp,
  isDesktop,
  licenseActivate,
  licenseInfo as fetchLicenseInfo,
  listenDeployProgress,
  listContainers,
  removeApp,
  assetBase,
  fetchApp,
  fetchCatalog,
  repoApps as fetchRepoApps,
  repoCheck,
  repoSync,
  updateApp as updateAppRemote,
  type LicenseInfo,
  type RemoteContainer,
  type RepoApp,
  type RepoSyncReport,
  repoBundles,
  skillInstall as installSkill,
  skillVersions as fetchSkillVersions,
} from '@/services/bridge'
import type { AppDef, AppState, BackupRecord, Instance, NasConn, Task, TunnelChannel } from '@/types'
import type { RepoBundle } from '@/services/bridge'

let seq = 0
const uid = (p: string) => `${p}-${++seq}-${Date.now().toString(36)}`

/** 仓库里各应用的最新版本（模拟「检查更新」的返回值） */
const LATEST: Record<string, string> = {
  jellyfin: '10.11.0',
  qbittorrent: '5.0.1',
  'uptime-kuma': '1.24.0',
  n8n: '1.70.2',
}

const sleepLines = [
  '正在连接 NAS（SSH）…',
  '已连接，检查 Docker 环境…',
  '预检：磁盘空间、端口、镜像源…',
  '创建数据目录…',
  '拉取镜像…',
  '渲染 compose 并启动容器…',
  '等待健康检查通过…',
  '已完成，可以打开了',
]

/** 从 docker 的 Ports 字段里抠出宿主端口，例如 0.0.0.0:8096->8096/tcp */
function hostPortOf(ports: string): number {
  const m = ports.match(/:(\d+)->/)
  return m ? Number(m[1]) : 0
}

function tagOf(image: string): string {
  const parts = image.split(':')
  return parts.length > 1 ? parts[parts.length - 1] : 'latest'
}

function stateOf(state: string): AppState {
  if (state === 'running') return 'running'
  if (state === 'exited' || state === 'created' || state === 'paused') return 'stopped'
  return 'error'
}

export const usePanelStore = defineStore('panel', {
  state: () => ({
    /** NAS 是否在线（真实实现由 SSH 心跳决定） */
    connected: true,
    // 默认留空：不把开发者的内网信息带进发行版
    nas: {
      ip: '',
      sshPort: 22,
      user: '',
      password: '',
      dataRoot: '/data/docker',
    } as NasConn,
    license: {
      // 未激活前一律按基础版处理，避免默认展示 Plus 权益
      tier: 'base' as 'base' | 'plus',
      code: '',
      plusUntil: '',
      activatedAt: '',
      // 授权设备由真实数据推导（见 SubscriptionView），这里不再写死
      devices: [] as { id: string; name: string; ip: string; machineId: string; active: boolean }[],
    },
    apps: APPS as AppDef[],
    instances: INSTANCES as Instance[],
    /** 通道默认空：之前写死的 3 条与实际不符 */
    channels: [] as TunnelChannel[],
    /** frps 是否在线（检测结果持久化，切页不重置） */
    tunnelOnline: false,
    /** 同步中（放在 store 里，切页不中断也不丢状态） */
    syncing: false,
    backups: BACKUPS as BackupRecord[],
    /** 穿通配置（frps 在用户自己的服务器上） */
    tunnel: {
      serverAddr: '',
      serverPort: 7000,
      token: '',
      dashboardPort: 7500,
    },
    licenseInfo: null as LicenseInfo | null,
    /** 云仓库同步状态 */
    repo: { version: '', total: 0, changed: 0, syncedAt: '' },
    /** 仓库里的模板（有值时商店页以它为准） */
    repoApps: [] as RepoApp[],
    /** 公开目录（元数据）：未激活也能看全部模板 */
    catalogDefs: [] as AppDef[],
    iconBase: '',
    /** 同步到本地的套件 */
    bundles: [] as RepoBundle[],
    /** 最近一次自动升级的厂商 skill（用于提示） */
    skillUpdates: [] as { brand: string; from: string | null; to: string }[],
    /** 备份/迁移的目标目录，默认放在数据根目录下 */
    backupDir: '/data/docker/.backups',
    tasks: [] as Task[],
    taskDrawerOpen: false,
    /** 顶栏全局搜索词，商店页消费 */
    keyword: '',
    /** 我的应用的状态筛选，顶栏「N 个更新」跳转会改成 update */
    appsFilter: 'all' as 'all' | 'running' | 'stopped' | 'error' | 'update',
    theme: loadTheme() as Theme,
    /** 用户选的 NAS 品牌，决定控制通道（官方 skill / SSH） */
    brand: ((): BrandId => {
      try {
        const v = localStorage.getItem('np-brand') as BrandId | null
        if (v && BRANDS.some((b) => b.id === v)) return v
      } catch {
        /* 忽略 */
      }
      return 'zspace'
    })(),
    /** 向导探测到的 compose 能力，部署时决定用哪条命令 */
    composeMode: 'v2' as 'v2' | 'v1' | 'none',
    /** NAS 上的原始容器列表（含非本软件创建的） */
    containers: [] as RemoteContainer[],
    /** 最近一次 NAS 探测结果（架构/内存/Docker） */
    nasArch: '' as '' | 'amd64' | 'arm64',
    nasMemGb: 0,
    nasDocker: '',
    nasCompose: 'none' as 'v2' | 'v1' | 'none',
    /** 侧栏主机实时卡（真实实现由 SSH 定时采样） */
    host: {
      docker: '24.0.7',
      cpu: 22.5,
      mem: 57.5,
      disk: 32.0,
    },
  }),

  getters: {
    installedKeys: (s) => new Set(s.instances.map((i) => i.appKey)),
    runningCount: (s) => s.instances.filter((i) => i.state === 'running').length,
    errorCount: (s) => s.instances.filter((i) => i.state === 'error').length,
    activeTaskCount: (s) => s.tasks.filter((t) => t.status === 'running').length,
    isPlus: (s) => (s.licenseInfo?.tier ?? s.license.tier) === 'plus',
    /** 顶栏角标：还没在任务中心看过的任务数 */
    unreadTaskCount: (s) => s.tasks.filter((t) => !t.read).length,
    /** 商店页数据源：同步过仓库就用仓库，否则用随包的完整目录快照 */
    catalog: (s): AppDef[] => {
      if (!s.catalogDefs.length) return PREVIEW_CATALOG
      const full = new Map(s.repoApps.map((a) => [a.key, repoAppToDef(a, s.iconBase)]))
      return s.catalogDefs.map((d) => full.get(d.key) ?? d)
    },
    /** 是否已激活（安装需要授权下载模板） */
    catalogReady: (s): boolean => !!s.license.code,
    updatable: (s) => s.instances.filter((i) => i.latestVersion && i.latestVersion !== i.version),
    updatableCount(): number {
      return this.updatable.length
    },
    /** NAS 上不是本软件创建的容器（首次连接时给用户看"你原来就有这些"） */
    externalContainers: (s) => s.containers.filter((c) => !c.managed),
  },

  actions: {
    toggleTheme() {
      this.theme = this.theme === 'dark' ? 'light' : 'dark'
      applyTheme(this.theme)
    },

    /** 选品牌：顺手把 SSH 端口换成该品牌默认值 */
    applyProbe(r: { arch: 'amd64' | 'arm64'; memGb: number; dockerVersion: string; compose: 'v2' | 'v1' | 'none' }) {
      this.nasArch = r.arch
      this.nasMemGb = r.memGb
      this.nasDocker = r.dockerVersion
      this.nasCompose = r.compose
    },

    setBrand(id: BrandId) {
      this.brand = id
      this.nas.sshPort = brandOf(id).defaultSshPort
      try {
        localStorage.setItem('np-brand', id)
      } catch {
        /* 忽略 */
      }
    },

    isInstalled(key: string): boolean {
      return this.instances.some((i) => i.appKey === key)
    },

    instanceOf(key: string): Instance | undefined {
      return this.instances.find((i) => i.appKey === key)
    },

    /** 模拟一个异步任务（浏览器里用） */
    /** 打开任务中心（看过即清零角标） */
    openTasks() {
      this.taskDrawerOpen = true
      this.markTasksRead()
    },

    markTasksRead() {
      for (const t of this.tasks) t.read = true
    },

    runTask(
      title: string,
      subtitle: string,
      lines: string[] = sleepLines,
      onDone?: () => void,
      opts: { silent?: boolean } = {},
    ) {
      const task: Task = {
        id: uid('task'),
        title,
        subtitle,
        status: 'running',
        progress: 4,
        logs: [],
        startedAt: Date.now(),
        read: this.taskDrawerOpen,
      }
      this.tasks.unshift(task)
      // 后台任务（如检查更新）不抢焦点，只亮角标
      if (!opts.silent) this.taskDrawerOpen = true
      const id = task.id

      let i = 0
      const timer = setInterval(() => {
        const t = this.tasks.find((x) => x.id === id)
        if (!t) {
          clearInterval(timer)
          return
        }
        if (i < lines.length) {
          t.logs.push(lines[i])
          t.progress = Math.min(96, Math.round(((i + 1) / lines.length) * 100))
          i += 1
          return
        }
        clearInterval(timer)
        const done = this.tasks.find((x) => x.id === id)
        if (done) {
          done.progress = 100
          done.status = 'success'
          done.logs.push('任务完成')
        }
        onDone?.()
      }, 380)

      return task
    },

    /** 真实任务：跑一个异步操作，把它的输出写进任务日志（支持流式推送） */
    runRealTask(
      title: string,
      subtitle: string,
      op: (push: (line: string) => void, taskId: string) => Promise<string>,
    ) {
      const taskId = uid('task')
      const task: Task = {
        id: taskId,
        title,
        subtitle,
        status: 'running',
        progress: 15,
        logs: ['连接 NAS（SSH）…'],
        startedAt: Date.now(),
        read: this.taskDrawerOpen,
      }
      this.tasks.unshift(task)
      this.taskDrawerOpen = true
      const pick = () => this.tasks.find((x) => x.id === taskId)
      const push = (line: string) => {
        const t = pick()
        if (t && line) t.logs.push(line)
      }

      op(push, taskId)
        .then((out) => {
          const t = pick()
          if (!t) return
          const lines = out.split('\n').map((l) => l.trimEnd()).filter(Boolean)
          for (const line of lines.slice(-30)) t.logs.push(line)
          t.progress = 100
          t.status = 'success'
          t.logs.push('完成')
        })
        .catch((e: unknown) => {
          const t = pick()
          if (!t) return
          t.progress = 100
          t.status = 'error'
          const msg = e instanceof Error ? e.message : String(e)
          for (const line of msg.split('\n').filter(Boolean).slice(0, 8)) t.logs.push(line)
          t.nextAction =
            '看「我的应用 → 日志」进一步排查；常见原因：端口被占、镜像拉取失败、账号密码或权限不对'
        })
    },

    /** 从 NAS 拉容器列表，映射成界面实例（真实模式） */
    async refreshContainers(): Promise<void> {
      if (!isDesktop()) return
      const rows = await listContainers(this.nas)
      this.containers = rows
      const managed = rows.filter((r) => r.managed && r.appKey)
      // 多容器模板（如 Immich 有 server/db/redis）按 appKey 归并，优先取带端口的那个当门面
      const byApp = new Map<string, RemoteContainer>()
      for (const r of managed) {
        const cur = byApp.get(r.appKey)
        if (!cur || (!cur.ports && r.ports)) byApp.set(r.appKey, r)
      }
      const next: Instance[] = Array.from(byApp.values()).map((r) => {
        const app = this.apps.find((a) => a.key === r.appKey)
        const port = hostPortOf(r.ports)
        const path = `${this.nas.dataRoot.replace(/\/+$/, '')}/${r.appKey}`
        return {
          id: r.id || r.name,
          appKey: r.appKey,
          name: app?.name ?? r.appKey,
          state: stateOf(r.state),
          hostPort: port,
          path,
          memMb: 0,
          cpu: 0,
          uptime: r.status,
          version: tagOf(r.image),
          url: port ? `http://${this.nas.ip}:${port}${app?.ports[0]?.path ?? ''}` : '',
        }
      })
      this.instances = next
    },

    /** 安装：真实模式走 compose 部署，浏览器里走模拟 */
    install(
      app: AppDef,
      opts: {
        hostPort: number
        dataRoot: string
        env: Record<string, string>
        files?: { path: string; content: string }[]
      },
    ) {
      if (isDesktop()) {
        const built = buildSpec(app, { ...opts, composeMode: this.composeMode, mirror: this.isPlus })
        this.runRealTask(`安装 ${app.name}`, `端口 ${opts.hostPort} · ${opts.dataRoot}`, async (push, taskId) => {
          if (built.error || !built.spec) throw new Error(built.error ?? '部署规格生成失败')
          // 订阅后端推来的实时输出（docker pull 进度）
          const off = await listenDeployProgress(taskId, push)
          try {
            const res = await deployApp(this.nas, built.spec, taskId)
            await this.refreshContainers()
            return res.output || '部署完成'
          } finally {
            off()
          }
        })
        return
      }

      const port = opts.hostPort
      this.runTask(`安装 ${app.name}`, `端口 ${port} · ${opts.dataRoot}`, sleepLines, () => {
        if (this.isInstalled(app.key)) return
        this.instances.push({
          id: uid('inst'),
          appKey: app.key,
          name: app.name,
          state: 'running',
          hostPort: port,
          path: opts.dataRoot,
          memMb: 96,
          cpu: 0.3,
          uptime: '刚刚启动',
          version: app.version,
          url: `http://${this.nas.ip}:${port}${app.ports[0]?.path ?? ''}`,
        })
      })
    },

    /** 卸载 */
    uninstall(inst: Instance, keepData = true) {
      if (isDesktop()) {
        const app = this.apps.find((a) => a.key === inst.appKey)
        const parent = inst.path.replace(/\/[^/]+$/, '')
        const built = app
          ? buildSpec(app, {
              hostPort: inst.hostPort,
              dataRoot: parent,
              env: {},
              composeMode: this.composeMode,
            })
          : { error: '模板缺失' }
        this.runRealTask(`卸载 ${inst.name}`, keepData ? '保留数据目录' : '数据移入 .trash', async () => {
          if (built.error || !built.spec) throw new Error(built.error ?? '规格生成失败')
          const res = await removeApp(this.nas, built.spec, keepData)
          await this.refreshContainers()
          return res.output || '已卸载'
        })
        return
      }

      this.runTask(
        `卸载 ${inst.name}`,
        keepData ? '保留数据目录' : '同时删除数据（移入 .trash）',
        [
          `停止容器 naspanel-${inst.appKey}…`,
          '移除容器与网络…',
          keepData ? '保留数据目录不动' : '将数据目录移入 .trash，30 天后清理',
          '清理端口占用记录…',
          '卸载完成',
        ],
        () => {
          this.instances = this.instances.filter((i) => i.id !== inst.id)
        },
      )
    },

    /** 启停 / 重启 */
    setState(inst: Instance, state: AppState) {
      const action = state === 'running' ? (inst.state === 'running' ? 'restart' : 'start') : 'stop'
      if (isDesktop()) {
        const label = action === 'start' ? `启动 ${inst.name}` : action === 'stop' ? `停止 ${inst.name}` : `重启 ${inst.name}`
        this.runRealTask(label, `容器 naspanel-${inst.appKey}`, async () => {
          const res = await containerAction(this.nas, `naspanel-${inst.appKey}`, action)
          await this.refreshContainers()
          return res.output || '已执行'
        })
        return
      }

      const label =
        state === 'running' ? `启动 ${inst.name}` : state === 'stopped' ? `停止 ${inst.name}` : `重启 ${inst.name}`
      this.runTask(label, `端口 ${inst.hostPort}`, [label + '…', '等待容器状态…', '完成'], () => {
        const target = this.instances.find((i) => i.id === inst.id)
        if (target) {
          target.state = state
          target.uptime = state === 'running' ? '刚刚启动' : '已停止'
        }
      })
    },

    /** 检查更新：仓库最新版本 vs 容器实际版本 */
    checkUpdates() {
      this.runTask('检查更新', '对比仓库最新版本与容器镜像', [
        '读取已部署实例…',
        '向仓库查询最新版本…',
        '对比镜像 digest…',
        '检查完成',
      ], () => {
        for (const inst of this.instances) {
          const latest = LATEST[inst.appKey]
          if (latest && latest !== inst.version) inst.latestVersion = latest
        }
      }, { silent: true })
    },

    /** 在线更新：真实模式拉镜像 + 重建 + 健康检查 + 失败回滚 */
    updateApp(inst: Instance) {
      const to = inst.latestVersion
      if (!to) return

      if (isDesktop()) {
        const app = this.apps.find((a) => a.key === inst.appKey)
        const parent = inst.path.replace(/\/[^/]+$/, '')
        if (!app) {
          this.runRealTask(`更新 ${inst.name}`, '', async () => {
            throw new Error('模板缺失，无法更新')
          })
          return
        }
        const built = buildSpec(app, {
          hostPort: inst.hostPort,
          dataRoot: parent,
          env: {},
          composeMode: this.composeMode,
        })
        this.runRealTask(`更新 ${inst.name}`, `v${inst.version} → v${to}`, async () => {
          if (built.error || !built.spec) throw new Error(built.error ?? '规格生成失败')
          const res = await updateAppRemote(this.nas, built.spec)
          await this.refreshContainers()
          return res.output || '更新完成'
        })
        return
      }

      const from = inst.version
      this.runTask(`更新 ${inst.name}`, `v${from} → v${to}`, [
        '保存当前 compose 与参数快照…',
        `把 ${inst.appKey}:${from} 标记为 :prev（可回滚）…`,
        `拉取 ${inst.appKey}:${to}…`,
        '重建容器…',
        '等待健康检查通过…',
        '更新完成，旧版本镜像保留 7 天，可从快照回滚',
      ], () => {
        const target = this.instances.find((i) => i.id === inst.id)
        if (!target) return
        target.version = to
        target.latestVersion = undefined
        target.uptime = '刚刚更新'
        if (target.state === 'error') target.state = 'running'
      })
    },

    /** 日志：真实模式读 docker logs */
    async fetchLogs(inst: Instance): Promise<string> {
      return this.fetchLogsByName(`naspanel-${inst.appKey}`)
    },

    /** 按容器名读日志（外部容器也能看） */
    async fetchLogsByName(containerName: string): Promise<string> {
      if (isDesktop()) {
        return containerLogs(this.nas, containerName)
      }
      return [
        '2026-11-30 16:41:02 [INFO]  starting server',
        '2026-11-30 16:41:02 [INFO]  config loaded from /config',
        '2026-11-30 16:41:03 [INFO]  listen on 0.0.0.0:8096',
        '（浏览器预览：桌面端会读取真实 docker logs）',
      ].join('\n')
    },

    /** 读一次本地授权（验签通过才算数） */
    async refreshLicense(): Promise<void> {
      if (!isDesktop()) return
      try {
        const info = await fetchLicenseInfo()
        if (!info) return
        this.licenseInfo = info
        this.license.tier = info.tier === 'plus' ? 'plus' : 'base'
        this.license.code = info.code
        this.license.plusUntil = new Date(info.updateUntil * 1000).toISOString().slice(0, 10)
      } catch {
        /* 没激活或文件损坏，界面按未激活处理 */
      }
    },

    /** 激活：走真接口，切档位 */
    async activateLicense(code: string, email?: string): Promise<LicenseInfo> {
      const info = await licenseActivate(this.nas, code.trim(), undefined, email)
      this.licenseInfo = info
      this.license.tier = info.tier === 'plus' ? 'plus' : 'base'
      this.license.code = info.code
      this.license.plusUntil = new Date(info.updateUntil * 1000).toISOString().slice(0, 10)
      return info
    },

    /** 启动/定时调用：服务器有新版就静默同步，返回变化数量 */
    async autoSyncRepo(): Promise<number> {
      if (!isDesktop() || !this.licenseInfo) return 0
      try {
        const check = await repoCheck(undefined)
        if (!check.needSync) return 0
        const report = await this.syncRepo()
        return report.changed.length
      } catch {
        return 0
      }
    },

    /** 同步完仓库后调用：把仓库里的 skill 自动升到本机，返回更新了哪些品牌 */
    async updateSkills(): Promise<{ brand: string; from: string | null; to: string }[]> {
      if (!isDesktop()) return []
      try {
        const list = await fetchSkillVersions()
        const updated: { brand: string; from: string | null; to: string }[] = []
        for (const v of list) {
          if (!v.needsUpdate || !v.available) continue
          await installSkill(v.brand)
          updated.push({ brand: v.brand, from: v.installed, to: v.available })
        }
        this.skillUpdates = updated
        return updated
      } catch {
        return []
      }
    },

    /** 读本地已同步的模板（不联网） */
    /** 读本地的套件定义（随仓库同步） */
    async loadBundles(): Promise<void> {
      if (!isDesktop()) return
      if (!this.isPlus) {
        this.bundles = []
        return
      }
      try {
        this.bundles = await repoBundles()
      } catch {
        this.bundles = []
      }
    },

    /**
     * 一键安装套件：按顺序装、共用一次端口预检、任一步失败回滚已装部分（保留数据）。
     */
    async installBundle(bundle: RepoBundle): Promise<void> {
      const apps: AppDef[] = []
      const missing: { appKey: string }[] = []
      for (const ref of bundle.apps) {
        try {
          const d = await this.ensureAppDetail(ref.appKey)
          if (d) apps.push(d)
          else missing.push({ appKey: ref.appKey })
        } catch {
          missing.push({ appKey: ref.appKey })
        }
      }
      if (missing.length) {
        throw new Error(`套件里的应用没找到：${missing.map((m) => m.appKey).join('、')}`)
      }
      const todo = apps.filter((a) => !this.isInstalled(a.key))
      if (!todo.length) {
        ElMessage.info('这个套件已经装好了')
        return
      }

      // 端口一次性预检：把本次要用的端口和本机已占用的都算进去
      const used = new Set(this.instances.map((i) => i.hostPort))
      const taken = new Set<number>()
      if (isDesktop()) {
        try {
          const report = await checkPorts(this.nas)
          for (const p of report.listening) taken.add(p)
          for (const p of report.dockerPorts) taken.add(p)
        } catch {
          // 预检失败不阻断，安装时仍会逐端口校验
        }
      }
      const ports: Record<string, number> = {}
      for (const app of todo) {
        let port = app.ports[0]?.host ?? 0
        while (taken.has(port) || used.has(port)) port += 1
        taken.add(port)
        used.add(port)
        ports[app.key] = port
      }

      this.runRealTask(`安装套件：${bundle.name}`, `${todo.length} 个应用`, async (push, taskId) => {
        const installed: AppDef[] = []
        try {
          for (let i = 0; i < todo.length; i += 1) {
            const app = todo[i]
            push(`第 ${i + 1}/${todo.length} 个：${app.name}`)
            const port = ports[app.key]
            const built = buildSpec(app, {
              hostPort: port,
              dataRoot: `${this.nas.dataRoot.replace(/\/+$/, '')}/${app.key}`,
              env: {},
              composeMode: this.composeMode,
            })
            if (built.error || !built.spec) throw new Error(built.error ?? '部署规格生成失败')
            const off = await listenDeployProgress(taskId, push)
            try {
              await deployApp(this.nas, built.spec, taskId)
            } finally {
              off()
            }
            installed.push(app)
            push(`${app.name} 完成（端口 ${port}）`)
          }
        } catch (e) {
          // 回滚：只 down，不删数据；重试时已装的应用会被跳过
          for (const app of installed) {
            try {
              const built = buildSpec(app, {
                hostPort: ports[app.key],
                dataRoot: `${this.nas.dataRoot.replace(/\/+$/, '')}/${app.key}`,
                env: {},
                composeMode: this.composeMode,
              })
              if (built.spec) await removeApp(this.nas, built.spec, true)
            } catch {
              // 回滚失败不掩盖原始错误
            }
          }
          throw e
        } finally {
          await this.refreshContainers().catch(() => undefined)
        }
        return `套件安装完成：${installed.map((a) => a.name).join('、')}`
      })
    },

    async loadCatalog(): Promise<void> {
      if (!isDesktop()) return
      if (!this.iconBase) {
        this.iconBase = await assetBase().catch(() => '')
      }
      try {
        this.repoApps = await fetchRepoApps()
      } catch {
        /* 还没下载过任何模板，按需取 */
      }
      try {
        const cat = await fetchCatalog()
        // 商店只展示应用；套件在套件页、技能单独管理
        const apps = cat.apps.filter((a) => a.kind === 'app')
        this.catalogDefs = apps.map((a) => catalogToDef(a))
        this.repo = {
          version: cat.repoVersion,
          total: apps.length,
          changed: 0,
          syncedAt: this.repo.syncedAt,
        }
      } catch {
        /* 断网时回退到内置目录快照 */
        if (!this.catalogDefs.length) this.catalogDefs = []
      }
    },

    /** 安装前确保这个模板的文件已下载（返回带 recipe 的完整定义） */
    async ensureAppDetail(key: string): Promise<AppDef | undefined> {
      const cached = this.repoApps.find((a) => a.key === key)
      if (cached) return repoAppToDef(cached, this.iconBase)
      const raw = await fetchApp(key)
      this.repoApps.push(raw)
      const def = repoAppToDef(raw, this.iconBase)
      const i = this.catalogDefs.findIndex((a) => a.key === key)
      if (i >= 0) this.catalogDefs[i] = def
      return def
    },

    /** 同步云仓库（验签 + 增量） */
    async syncRepo(baseUrl?: string): Promise<RepoSyncReport> {
      if (this.syncing) throw new Error('正在同步，请稍候')
      this.syncing = true
      try {
        return await this.doSyncRepo(baseUrl)
      } finally {
        this.syncing = false
      }
    },

    async doSyncRepo(baseUrl?: string): Promise<RepoSyncReport> {
      const report = await repoSync(baseUrl)
      this.repo = {
        version: report.repoVersion,
        total: report.total,
        changed: report.changed.length,
        syncedAt: new Date().toLocaleString('zh-CN'),
      }
      await this.loadCatalog()
      await this.loadBundles()
      await this.updateSkills()
      return report
    },

    addChannel(input: Omit<TunnelChannel, 'id' | 'status'>) {
      this.channels.push({ ...input, id: uid('ch'), status: 'online' })
    },

    removeChannel(id: string) {
      this.channels = this.channels.filter((c) => c.id !== id)
    },

    /** 一键备份：配置快照 + 数据卷，写入校验文件 */
    runBackup(kind: BackupRecord['kind']) {
      const now = new Date()
      const stamp = `${now.getFullYear()}${String(now.getMonth() + 1).padStart(2, '0')}${String(
        now.getDate(),
      ).padStart(2, '0')}-${String(now.getHours()).padStart(2, '0')}${String(now.getMinutes()).padStart(2, '0')}`
      const lines = [
        `检查 ${this.backupDir} 剩余空间…`,
        `保存 compose 与参数快照（${this.instances.length} 个实例）…`,
        kind === 'config' ? '打包配置文件…' : '增量打包容器数据卷（排除缓存与 .trash）…',
        kind === 'full' ? '打包媒体库（体积大，耗时较长）…' : '跳过媒体库（可选择全量备份）…',
        '写入 sha256 校验文件…',
        `备份完成：${this.backupDir}/naspanel-${stamp}.tar.zst`,
      ]
      this.runTask(
        '一键备份',
        kind === 'config' ? '仅配置' : kind === 'data' ? '配置 + 数据卷' : '全量（含媒体）',
        lines,
        () => {
          this.backups.unshift({
            id: uid('bk'),
            name: `naspanel-${stamp}`,
            kind,
            size: kind === 'config' ? '18 MB' : kind === 'data' ? '842 MB' : '1.9 TB',
            createdAt: `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, '0')}-${String(
              now.getDate(),
            ).padStart(2, '0')} ${String(now.getHours()).padStart(2, '0')}:${String(now.getMinutes()).padStart(2, '0')}`,
            contents:
              kind === 'config'
                ? ['compose 与参数快照', '环境变量（已脱敏）']
                : ['compose 与参数快照', '容器数据卷', 'sha256 校验文件'],
            status: 'ok',
          })
        },
      )
    },

    /** 从备份恢复：停容器 → 还原 → 重建 → 健康检查 */
    restoreBackup(rec: BackupRecord) {
      this.runTask(`从 ${rec.name} 恢复`, `备份于 ${rec.createdAt}`, [
        '校验备份完整性（sha256）…',
        `停止容器（${this.instances.length} 个）…`,
        '还原配置与数据卷…',
        '按备份中的 compose 快照重建容器…',
        '等待健康检查通过…',
        '恢复完成',
      ])
    },

    deleteBackup(id: string) {
      this.backups = this.backups.filter((b) => b.id !== id)
    },

    /** 从 NAS 读取真实备份列表（真实模式） */
    async refreshBackups(): Promise<void> {
      if (!isDesktop()) return
      const entries = await backupList(this.nas, this.backupDir)
      this.backups = entries.map((e) => {
        const name = e.file.split('/').pop() ?? e.file
        const appKey = name.split('-')[0] ?? ''
        const d = new Date(e.mtime * 1000)
        const size = e.size >= 1073741824 ? `${(e.size / 1073741824).toFixed(1)} GB`
          : e.size >= 1048576 ? `${(e.size / 1048576).toFixed(0)} MB`
          : `${Math.max(1, Math.round(e.size / 1024))} KB`
        return {
          id: e.file,
          name,
          kind: 'data' as const,
          size,
          createdAt: d.toLocaleString('zh-CN'),
          contents: [name],
          status: 'ok' as const,
          file: e.file,
          appKey,
        }
      })
    },

    /** 真实备份：把每个已装应用的数据目录打成 tar.gz（Plus 权益） */
    async realBackup(kind: BackupRecord['kind']): Promise<void> {
      if (!this.isPlus) throw new Error('备份 / 恢复 / 迁移是 Plus 权益，请先在「设置 → 授权」升级 Plus')
      const targets = this.instances.filter((i) => i.state === 'running')
      if (!targets.length) throw new Error('没有正在运行的应用可备份')
      const ts = new Date().toISOString().slice(0, 19).replace(/[-:T]/g, '')
      this.runRealTask(`备份 ${targets.length} 个应用`, `目录 ${this.backupDir}`, async (push) => {
        for (const inst of targets) {
          push(`打包 ${inst.name}（${inst.path}）…`)
          const r = await backupCreate(this.nas, {
            appKey: inst.appKey,
            dataDir: inst.path,
            backupDir: this.backupDir,
            container: `naspanel-${inst.appKey}`,
            project: `naspanel-${inst.appKey}`,
          })
          push(`完成 ${r.file} · ${(r.size / 1048576).toFixed(1)} MB · sha256 ${r.sha256.slice(0, 12)}…`)
        }
        await this.refreshBackups()
        return `备份完成（${ts}）`
      })
      void kind
    },

    /** 真实恢复（Plus 权益） */
    async restoreReal(rec: BackupRecord): Promise<void> {
      if (!this.isPlus) throw new Error('备份 / 恢复 / 迁移是 Plus 权益，请先在「设置 → 授权」升级 Plus')
      if (!rec.file) return
      const appKey = rec.appKey ?? ''
      if (!appKey) throw new Error('这个备份认不出归属应用，无法自动恢复')
      const inst = this.instances.find((i) => i.appKey === appKey)
      const dataDir = inst?.path ?? `${this.nas.dataRoot.replace(/\/+$/, '')}/${appKey}`
      await backupRestore(
        this.nas,
        {
          appKey,
          dataDir,
          backupDir: this.backupDir,
          container: `naspanel-${appKey}`,
          project: `naspanel-${appKey}`,
        },
        rec.file,
      )
      await this.refreshContainers()
    },

    /** 换 NAS 迁移：源 NAS 打包 → 本机中转 → 目标 NAS 还原并起容器（Plus 权益） */
    migrateTo(target: { ip: string; sshPort: number; user: string; password: string; dataRoot: string }) {
      if (!this.isPlus) {
        ElMessage.warning('备份 / 恢复 / 迁移是 Plus 权益')
        return
      }
      const apps = this.instances.filter((i) => i.state === 'running')
      if (!apps.length) {
        ElMessage.warning('没有正在运行的应用可迁移')
        return
      }
      const source = this.nas
      this.runRealTask(
        `迁移到 ${target.ip}`,
        `${apps.length} 个应用 → ${target.dataRoot}`,
        async (push) => {
          let done = 0
          for (const inst of apps) {
            push(`打包 ${inst.name}（${inst.path}）…`)
            const msg = await migrateApp(
              source,
              {
                ip: target.ip,
                sshPort: target.sshPort,
                user: target.user,
                password: target.password,
                dataRoot: target.dataRoot,
              },
              {
                appKey: inst.appKey,
                dataDir: inst.path,
                backupDir: this.backupDir,
                container: `naspanel-${inst.appKey}`,
                project: `naspanel-${inst.appKey}`,
              },
              target.dataRoot,
            )
            push(msg)
            done += 1
          }
          this.license.devices.push({
            id: uid('dev'),
            name: `迁移目标 ${target.ip}`,
            ip: target.ip,
            machineId: '待采集',
            active: true,
          })
          return `迁移完成：${done} 个应用 → ${target.ip}`
        },
      )
    },
  },
})
