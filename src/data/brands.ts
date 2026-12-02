/**
 * NAS 品牌适配表。
 *
 * 控制通道分两类：
 *  - skill：厂商官方 skill（CLI）——免密码、走官方 API，适合小白
 *  - ssh：通用 SSH + sudo——兜底，任何 Linux 底层都能用
 *
 * 飞牛 fnos-cli 是 MIT，随安装包分发；极空间 zspace-cli 体积大、更新快，首次使用时下载。
 */
export type BrandId = 'zspace' | 'fnos' | 'synology' | 'ugreen' | 'generic'

export type ControlChannel = 'skill' | 'ssh'

export interface BrandSkill {
  /** 目录名，对应 resources/skills/<id> */
  id: string
  name: string
  version: string
  license: string
  /** 是否需要联网首次下载 CLI */
  downloadOnFirstUse: boolean
  /** 授权命令（给用户看/复制） */
  loginCmd: string
  /** Docker 能力示例 */
  dockerCmd: string
}

export interface Brand {
  id: BrandId
  name: string
  defaultSshPort: number
  /** 数据目录形态提示 */
  dataRootHint: string
  channels: ControlChannel[]
  skill?: BrandSkill
  note: string
}

export const BRANDS: Brand[] = [
  {
    id: 'zspace',
    name: '极空间 ZOS',
    defaultSshPort: 10000,
    dataRootHint: '/tmp/zfsv3/sataN/<用户ID>/data/docker',
    channels: ['ssh', 'skill'],
    skill: {
      id: 'zspace',
      name: 'zspace-cli（官方 Skill）',
      version: '0.3.11',
      license: '官方 Skill 包',
      downloadOnFirstUse: true,
      loginCmd: 'zspace-cli --profile default login --no-open --auth-code-stdin',
      dockerCmd: 'zspace-cli docker containers --params {"action":"list"}',
    },
    note: '官方 skill 可免密码管理 Docker/Compose/应用中心；SSH 方式同样可用。',
  },
  {
    id: 'fnos',
    name: '飞牛 fnOS',
    defaultSshPort: 22,
    dataRootHint: '/vol1/<共享目录>/docker',
    channels: ['skill', 'ssh'],
    skill: {
      id: 'fnos',
      name: 'fnos-cli（官方 Skill）',
      version: '0.5.1',
      license: 'MIT',
      downloadOnFirstUse: true,
      loginCmd: 'fnos-cli --profile home --host <host> --port <port> login --authorize-only',
      dockerCmd: 'fnos-cli docker container ls --all',
    },
    note: '官方 skill 已随安装包分发，首次使用会自动下载 CLI；支持 Docker/Compose/应用中心/存储。',
  },
  {
    id: 'synology',
    name: '群晖 DSM',
    defaultSshPort: 22,
    dataRootHint: '/volume1/docker',
    channels: ['ssh'],
    note: '暂无官方 skill，走 SSH + sudo（DSM 7 需在「控制面板 → 终端机」开启 SSH）。',
  },
  {
    id: 'ugreen',
    name: '绿联 NAS',
    defaultSshPort: 22,
    dataRootHint: '/volume1/docker',
    channels: ['ssh'],
    note: '暂无官方 skill，走 SSH + sudo。',
  },
  {
    id: 'generic',
    name: '其他 Linux / 威联通',
    defaultSshPort: 22,
    dataRootHint: '/share/CACHEDEV1_DATA/docker 或 /data/docker',
    channels: ['ssh'],
    note: '通用 SSH 方式，只要能 sudo docker 就能用。',
  },
]

export const brandOf = (id: BrandId): Brand => BRANDS.find((b) => b.id === id) ?? BRANDS[BRANDS.length - 1]

export const hasSkill = (id: BrandId): boolean => !!brandOf(id).skill
