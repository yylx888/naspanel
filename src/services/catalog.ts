import type { AppDef, Tier } from '@/types'
import type { CatalogApp, RepoApp } from '@/services/bridge'
import type { Recipe } from '@/data/recipes'

/** 图标底色：按 key 稳定取一个，不随仓库顺序变 */
const COLORS = ['#3b82f6', '#8b5cf6', '#ec4899', '#f59e0b', '#10b981', '#06b6d4', '#f43f5e', '#6366f1']

function colorOf(key: string): string {
  let h = 0
  for (const ch of key) h = (h * 31 + ch.charCodeAt(0)) >>> 0
  return COLORS[h % COLORS.length]
}

/** 公开目录条目 → 卡片用定义（无 recipe，安装前会再取完整 meta） */
export function catalogToDef(a: CatalogApp): AppDef {
  return {
    key: a.key,
    name: a.name || a.key,
    category: a.category || '其他',
    summary: a.summary,
    tier: (a.tier === 'plus' ? 'plus' : 'base') as Tier,
    version: a.version,
    arch: ['amd64', 'arm64'],
    ports: [],
    env: [],
    requirements: { memMb: 512, diskGb: 1 },
    iconText: (a.name || a.key).slice(0, 1),
    verified: a.verified,
    score: a.score,
    color: colorOf(a.key),
  }
}

/** 仓库 meta.json → 界面用的模板定义（带可部署的 recipe） */
export function repoAppToDef(a: RepoApp, iconBase = ''): AppDef {
  const recipe: Recipe = {
    image: a.image,
    volumes: a.volumes
      .filter((v) => !!v.container)
      .map((v) => ({
        // shared 是共享目录（如 media），否则按「应用名/短名」分目录
        sub: v.shared || `${a.key}/${v.key}`,
        target: v.container,
        mode: v.mode === 'ro' ? ('ro' as const) : ('rw' as const),
      })),
    health: a.health
      ? {
          path: a.health.path || undefined,
          port: a.health.port || a.ports[0]?.container || 80,
          startPeriod: a.health.startPeriod || 60,
          scheme: a.health.scheme || '', 
        }
      : undefined,
  }

  return {
    key: a.key,
    name: a.name,
    category: a.category || '其他',
    summary: a.summary,
    tier: (a.tier === 'plus' ? 'plus' : 'base') as Tier,
    version: a.version || '',
    arch: (a.arch && a.arch.length ? a.arch : ['amd64', 'arm64']).filter(
      (x): x is 'amd64' | 'arm64' => x === 'amd64' || x === 'arm64',
    ),
    containers: (() => {
      const r = a.recipe as Recipe | undefined
      const list = (r?.services ?? []).map((sv) => ({
        name: sv.name,
        image: sv.image,
        ports: (sv.ports ?? []).map((p) => ({ host: p.host, container: p.container })),
      }))
      if (list.length) return list
      return [
        {
          name: a.key,
          image: a.image,
          ports: (a.ports ?? []).map((p) => ({ host: p.host, container: p.container })),
        },
      ]
    })(),
    verified: a.verified === true,
    score: a.score ?? 0,
    origin: a.origin === 'community' ? 'community' : 'curated',
    ports: a.ports.map((p) => ({
      name: p.name || 'web',
      container: p.container,
      host: p.host || p.container,
      protocol: (['http', 'tcp', 'udp'].includes(p.protocol) ? p.protocol : 'http') as
        | 'http'
        | 'tcp'
        | 'udp',
      path: p.path || undefined,
    })),
    env: a.env.map((e) => ({
      key: e.key,
      label: e.label || e.key,
      value: e.default,
      secret: e.secret,
      generate: e.generate || undefined,
    })),
    requirements: { memMb: 512, diskGb: 1 },
    iconText: (a.name || a.key).slice(0, 1),
    icon: iconBase ? `${iconBase.replace(/\/$/, '')}/icons/${a.key}.png` : undefined,
    color: colorOf(a.key),
    recipe: (a.recipe as Recipe) || recipe,
  }
}

/** 随客户端打包的模板目录快照（未激活/未同步时展示用，见 scripts/make-catalog-snapshot.mjs） */
export interface CatalogSnapshotApp {
  key: string
  name: string
  category: string
  summary: string
  tier: 'base' | 'plus'
  version: string
  arch: ('amd64' | 'arm64')[]
  ports: {
    name: string
    container: number
    host: number
    protocol: 'http' | 'tcp' | 'udp'
    path?: string
  }[]
  containers: number
  verified: boolean
  score: number
  iconText: string
  color: string
}

/**
 * 快照只用于「目录展示」：没有 compose/参数文件，不能直接安装。
 * 真正可安装的模板要在授权后从仓库同步（repoApps）。
 */
export function snapshotToDef(a: CatalogSnapshotApp): AppDef {
  return {
    key: a.key,
    name: a.name,
    category: a.category,
    summary: a.summary,
    tier: (a.tier === 'plus' ? 'plus' : 'base') as Tier,
    version: a.version,
    arch: (a.arch.length ? a.arch : ['amd64', 'arm64']).filter(
      (x): x is 'amd64' | 'arm64' => x === 'amd64' || x === 'arm64',
    ),
    ports: a.ports.map((p) => ({
      name: p.name || 'web',
      container: p.container,
      host: p.host || p.container,
      protocol: p.protocol,
      path: p.path,
    })),
    env: [],
    requirements: { memMb: 512, diskGb: 1 },
    iconText: a.iconText,
    color: a.color,
    verified: a.verified,
    score: a.score,
  }
}
