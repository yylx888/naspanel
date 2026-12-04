/**
 * 部署配方：模板 → 镜像 / 挂载 / 健康检查。
 *
 * 真实产品里这些字段来自云端仓库的 meta.json（方案 §6.3），现在先内置一份，
 * 保证「安装」能真的在 NAS 上跑起来。multi=true 表示需要多容器（数据库/缓存），
 * 当前 DeploySpec 只渲染单服务，这类模板会明确拒绝而不是装一半。
 */
export interface RecipeService {
  /** compose 服务名 */
  name: string
  /** 容器名后缀：naspanel-<app>-<short> */
  short: string
  image: string
  ports?: { host: number; container: number; protocol?: 'http' | 'tcp' | 'udp' }[]
  volumes?: { sub: string; target: string; mode?: 'rw' | 'ro' }[]
  /** 值里可用 $KEY 引用安装时填的参数 */
  env?: Record<string, string>
  health?: { path?: string; port: number; startPeriod?: number; scheme?: string }
  dependsOn?: string[]
  /** 以指定用户运行（如 "0:0"） */
  user?: string
  /** 覆盖镜像 CMD */
  command?: string[]
}

export interface Recipe {
  image: string
  /** 挂载：sub 是数据根目录下的子目录名，target 是容器内路径 */
  volumes?: { sub: string; target: string; mode?: 'rw' | 'ro' }[]
  /** 健康检查：容器内端口 + 路径；不填则用主端口 + "/" */
  health?: { path?: string; port: number; startPeriod?: number; scheme?: string }
  /** 多容器模板（Immich：server + db + redis） */
  services?: RecipeService[]
  /** 多容器时的主服务名 */
  primaryService?: string
  /** 安装前写入的配置文件（相对数据目录） */
  configs?: { path: string; content: string }[]
  /** 模板自带完整 compose（支持设备/套接字挂载），支持 {{DATA_ROOT}} / {{HOST_PORT}} 占位 */
  compose?: string
}

export const RECIPES: Record<string, Recipe> = {
  jellyfin: {
    image: 'jellyfin/jellyfin:10.10.3',
    volumes: [{ sub: 'jellyfin', target: '/config' }, { sub: 'media', target: '/media', mode: 'ro' }],
    health: { path: '/health', port: 8096 },
  },
  qbittorrent: {
    image: 'lscr.io/linuxserver/qbittorrent:4.6.7',
    volumes: [{ sub: 'qbittorrent', target: '/config' }, { sub: 'downloads', target: '/downloads' }],
    health: { path: '/', port: 8080 },
  },
  immich: {
    image: 'ghcr.io/immich-app/immich-server:v1.119.0',
    primaryService: 'immich-server',
    health: { path: '/api/server/ping', port: 2283, startPeriod: 120 },
    services: [
      {
        name: 'immich-server',
        short: 'server',
        image: 'ghcr.io/immich-app/immich-server:v1.119.0',
        ports: [{ host: 2283, container: 2283, protocol: 'http' }],
        volumes: [{ sub: 'immich/upload', target: '/usr/src/app/upload' }],
        env: {
          TZ: '$TZ',
          DB_HOSTNAME: 'database',
          DB_USERNAME: 'postgres',
          DB_PASSWORD: '$DB_PASSWORD',
          DB_DATABASE_NAME: 'immich',
          REDIS_HOSTNAME: 'redis',
        },
        health: { path: '/api/server/ping', port: 2283, startPeriod: 120 },
        dependsOn: ['database', 'redis'],
      },
      {
        name: 'database',
        short: 'db',
        image: 'docker.io/tensorchord/pgvecto-rs:pg14-v0.2.0',
        volumes: [{ sub: 'immich/db', target: '/var/lib/postgresql/data' }],
        env: {
          POSTGRES_USER: 'postgres',
          POSTGRES_PASSWORD: '$DB_PASSWORD',
          POSTGRES_DB: 'immich',
        },
      },
      {
        name: 'redis',
        short: 'redis',
        image: 'docker.io/redis:6.2-alpine',
      },
    ],
  },
  vaultwarden: {
    image: 'vaultwarden/server:1.32.4',
    volumes: [{ sub: 'vaultwarden', target: '/data' }],
    health: { path: '/alive', port: 80 },
  },
  memos: {
    image: 'neosmemo/memos:0.22.4',
    volumes: [{ sub: 'memos', target: '/var/opt/memos' }],
    health: { path: '/', port: 5230 },
  },
  kopia: {
    image: 'kopia/kopia:0.17.3',
    volumes: [{ sub: 'kopia', target: '/app/cache' }],
    health: { path: '/', port: 51515 },
  },
  syncthing: {
    image: 'lscr.io/linuxserver/syncthing:1.28.1',
    volumes: [{ sub: 'syncthing', target: '/config' }, { sub: 'sync', target: '/data' }],
    health: { path: '/', port: 8384 },
  },
  navidrome: {
    image: 'deluan/navidrome:0.53.3',
    volumes: [{ sub: 'navidrome', target: '/data' }, { sub: 'media/music', target: '/music', mode: 'ro' }],
    health: { path: '/', port: 4533 },
  },
  'uptime-kuma': {
    image: 'louislam/uptime-kuma:1.23.16',
    volumes: [{ sub: 'uptime-kuma', target: '/app/data' }],
    health: { path: '/', port: 3001 },
  },
  filebrowser: {
    image: 'filebrowser/filebrowser:v2.31.2',
    volumes: [{ sub: 'filebrowser', target: '/database' }, { sub: 'files', target: '/srv' }],
    health: { path: '/', port: 80 },
  },
  caddy: {
    image: 'caddy:2.8.4',
    volumes: [{ sub: 'caddy', target: '/data' }],
    health: { port: 80 },
  },
  emby: {
    image: 'emby/embyserver:4.8.11',
    volumes: [{ sub: 'emby', target: '/config' }, { sub: 'media', target: '/mnt/media', mode: 'ro' }],
    health: { path: '/', port: 8096 },
  },
  'code-server': {
    image: 'codercom/code-server:4.95.3',
    volumes: [{ sub: 'code-server', target: '/home/coder' }],
    health: { path: '/healthz', port: 8080 },
  },
  moviepilot: {
    image: 'jxxghp/moviepilot-v2:latest',
    volumes: [{ sub: 'moviepilot', target: '/config' }, { sub: 'media', target: '/media' }],
    health: { path: '/', port: 3001 },
  },
  n8n: {
    image: 'docker.n8n.io/n8nio/n8n:1.68.0',
    volumes: [{ sub: 'n8n', target: '/home/node/.n8n' }],
    health: { path: '/healthz', port: 5678 },
  },
  gitea: {
    image: 'gitea/gitea:1.22.6',
    volumes: [{ sub: 'gitea', target: '/data' }],
    health: { path: '/api/healthz', port: 3000 },
  },
  'home-assistant': {
    image: 'ghcr.io/home-assistant/home-assistant:2024.11.2',
    volumes: [{ sub: 'home-assistant', target: '/config' }],
    health: { path: '/', port: 8123, startPeriod: 120 },
  },
  frigate: {
    image: 'ghcr.io/blakeblackshear/frigate:0.14.1',
    volumes: [{ sub: 'frigate', target: '/config' }, { sub: 'frigate-media', target: '/media' }],
    health: { path: '/api/version', port: 5000, startPeriod: 120 },
  },
  grafana: {
    image: 'grafana/grafana:11.3.0',
    volumes: [{ sub: 'grafana', target: '/var/lib/grafana' }],
    health: { path: '/api/health', port: 3000 },
  },
}
