<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { ElMessage } from 'element-plus'
import PageHeader from '@/components/PageHeader.vue'
import { usePanelStore } from '@/stores/panel'
import type { RepoBundle } from '@/services/bridge'

const store = usePanelStore()
const busy = ref('')
const docsOpen = ref(false)
const docsTitle = ref('')
const docsBlocks = ref<MdBlock[]>([])

onMounted(async () => {
  // 等 IPC 就绪再读本地套件；首次拿不到时再补一次（WebView 刚起来时 IPC 可能还没通）
  await new Promise((r) => setTimeout(r, 500))
  await store.loadBundles()
  if (!store.bundles.length) {
    await new Promise((r) => setTimeout(r, 1200))
    await store.loadBundles()
  }
})

/** 没同步过仓库时，用内置的一份影音套件占位，保证界面不空 */
const fallback: RepoBundle[] = [
  {
    key: 'media-suite',
    name: '影音一条龙',
    summary: '订阅、下载、播放一次装齐；目录、命名、中文刮削按习惯预设好',
    version: '2.0.0',
    tier: 'plus',
    apps: [
      { appKey: 'qbittorrent', role: '下载', order: 1 },
      { appKey: 'moviepilot', role: '订阅·整理·刮削', order: 2 },
      { appKey: 'emby', role: '播放', order: 3 },
    ],
    docs: '',
  },
]

const bundles = computed<RepoBundle[]>(() => (store.bundles.length ? store.bundles : fallback))

function appOf(key: string) {
  return store.catalog.find((a) => a.key === key)
}

function isInstalled(key: string) {
  return store.isInstalled(key)
}

function installedCount(b: RepoBundle) {
  return b.apps.filter((r) => isInstalled(r.appKey)).length
}

function installedAll(b: RepoBundle) {
  return b.apps.length > 0 && installedCount(b) === b.apps.length
}

function progressOf(b: RepoBundle): number {
  if (!b.apps.length) return 0
  return Math.round((installedCount(b) / b.apps.length) * 100)
}

function portOf(key: string): number | null {
  const inst = store.instances.find((i) => i.appKey === key)
  if (inst) return inst.hostPort
  return appOf(key)?.ports[0]?.host ?? null
}

function urlOf(key: string): string {
  const inst = store.instances.find((i) => i.appKey === key)
  if (inst) return inst.url
  const port = portOf(key)
  return port ? `http://${store.nas.ip}:${port}` : ''
}

function installLabel(b: RepoBundle): string {
  if (installedAll(b)) return '已安装'
  return installedCount(b) ? '继续安装' : '一键安装'
}

async function startInstall(b: RepoBundle) {
  busy.value = b.key
  try {
    await store.installBundle(b)
  } catch (e) {
    ElMessage.error(e instanceof Error ? e.message : String(e))
  } finally {
    busy.value = ''
  }
}

/* ---------- 极简 Markdown 渲染（不引入依赖，也不用 v-html） ---------- */
type MdBlock =
  | { type: 'h2' | 'h3' | 'h4' | 'p' | 'li' | 'code' | 'hr'; text: string }
  | { type: 'table'; rows: string[][] }

function stripInline(text: string): string {
  return text.replace(/\*\*(.+?)\*\*/g, '$1').replace(/`([^`]+)`/g, '$1')
}

function renderMd(md: string): MdBlock[] {
  const out: MdBlock[] = []
  const lines = md.replace(/\r/g, '').split('\n')
  let inCode = false
  let code: string[] = []
  let table: string[][] = []

  const flushTable = () => {
    if (table.length) {
      out.push({ type: 'table', rows: table })
      table = []
    }
  }

  for (const raw of lines) {
    const line = raw.trimEnd()
    if (line.startsWith('```')) {
      if (inCode) {
        out.push({ type: 'code', text: code.join('\n') })
        code = []
        inCode = false
      } else {
        flushTable()
        inCode = true
      }
      continue
    }
    if (inCode) {
      code.push(raw)
      continue
    }
    if (!line.trim()) {
      flushTable()
      continue
    }
    if (line.startsWith('|')) {
      const cells = line.split('|').slice(1, -1).map((c) => stripInline(c.trim()))
      if (cells.every((c) => /^:?-{2,}:?$/.test(c))) continue
      table.push(cells)
      continue
    }
    flushTable()
    if (line.startsWith('### ')) out.push({ type: 'h4', text: stripInline(line.slice(4)) })
    else if (line.startsWith('## ')) out.push({ type: 'h3', text: stripInline(line.slice(3)) })
    else if (line.startsWith('# ')) {
      if (out.length || docsTitle.value) continue
      out.push({ type: 'h2', text: stripInline(line.slice(2)) })
    } else if (line.startsWith('---')) out.push({ type: 'hr', text: '' })
    else if (/^[-*] /.test(line)) out.push({ type: 'li', text: stripInline(line.slice(2)) })
    else if (/^\d+\. /.test(line))
      out.push({ type: 'li', text: stripInline(line.replace(/^\d+\. /, '')) })
    else out.push({ type: 'p', text: stripInline(line) })
  }
  flushTable()
  if (inCode && code.length) out.push({ type: 'code', text: code.join('\n') })
  return out
}

function openDocs(b: RepoBundle) {
  docsTitle.value = `${b.name} · 使用教程`
  docsBlocks.value = b.docs
    ? renderMd(b.docs)
    : [{ type: 'p', text: '这个套件还没附带教程，点「同步模板」后再试。' }]
  docsOpen.value = true
}
</script>

<template>
  <div class="bundles">
    <PageHeader title="套件" subtitle="一次点几下，装好一整条链路">
      <template #actions>
        <span class="np-tag np-tag--plus">Plus 会员内容</span>
      </template>
    </PageHeader>

    <div v-if="!store.bundles.length" class="sync-hint">
      还没同步套件列表，点「同步模板」后这里会显示最新套件与教程。
    </div>

    <section v-for="b in bundles" :key="b.key" class="bundle np-card np-card--hover">
      <header class="bundle__head">
        <div class="bundle__mark">{{ b.name.slice(0, 1) }}</div>
        <div class="bundle__id">
          <div class="bundle__name">
            {{ b.name }}
            <span class="bundle__ver">v{{ b.version }}</span>
          </div>
          <p class="bundle__summary">{{ b.summary }}</p>
        </div>
        <span v-if="installedAll(b)" class="np-tag np-tag--success">已安装</span>
        <span v-else-if="installedCount(b)" class="np-tag np-tag--warning">
          已装 {{ installedCount(b) }}/{{ b.apps.length }}
        </span>
        <span v-else class="np-tag">未安装</span>
      </header>

      <div class="apps">
        <div v-for="(ref, i) in b.apps" :key="ref.appKey" class="app">
          <span class="app__idx">{{ i + 1 }}</span>
          <span class="app__name">{{ appOf(ref.appKey)?.name ?? ref.appKey }}</span>
          <span class="app__role">{{ ref.role }}</span>
          <span class="app__port np-mono">{{ portOf(ref.appKey) ? ':' + portOf(ref.appKey) : '待分配' }}</span>
          <a
            v-if="urlOf(ref.appKey) && isInstalled(ref.appKey)"
            class="app__link"
            :href="urlOf(ref.appKey)"
            target="_blank"
            rel="noreferrer"
          >
            打开
          </a>
          <span v-else class="app__link is-off">{{ isInstalled(ref.appKey) ? '打开' : '未装' }}</span>
        </div>
      </div>

      <footer class="bundle__foot">
        <div class="state">
          <span class="state__text">
            {{ installedCount(b) }} / {{ b.apps.length }} 已安装
          </span>
          <span class="state__bar"><i :style="{ width: progressOf(b) + '%' }" /></span>
        </div>
        <div class="bundle__acts">
          <el-button @click="openDocs(b)">查看教程</el-button>
          <el-button
            type="primary"
            :loading="busy === b.key"
            :disabled="installedAll(b)"
            @click="startInstall(b)"
          >
            {{ installLabel(b) }}
          </el-button>
        </div>
      </footer>
    </section>

    <el-dialog v-model="docsOpen" :title="docsTitle" width="760px" top="6vh" align-center>
      <div class="docs">
        <template v-for="(blk, i) in docsBlocks" :key="i">
          <h4 v-if="blk.type === 'h2'" class="docs__h2">{{ blk.text }}</h4>
          <h5 v-else-if="blk.type === 'h3'" class="docs__h3">{{ blk.text }}</h5>
          <h6 v-else-if="blk.type === 'h4'" class="docs__h4">{{ blk.text }}</h6>
          <hr v-else-if="blk.type === 'hr'" class="docs__hr" />
          <pre v-else-if="blk.type === 'code'" class="docs__code">{{ blk.text }}</pre>
          <div v-else-if="blk.type === 'li'" class="docs__li">• {{ blk.text }}</div>
          <div v-else-if="blk.type === 'table'" class="docs__table">
            <div v-for="(row, ri) in blk.rows" :key="ri" class="docs__row" :class="{ 'is-head': ri === 0 }">
              <span v-for="(cell, ci) in row" :key="ci">{{ cell }}</span>
            </div>
          </div>
          <p v-else class="docs__p">{{ blk.text }}</p>
        </template>
      </div>
    </el-dialog>
  </div>
</template>

<style scoped>
.bundles {
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.sync-hint {
  padding: 12px 16px;
  border: 1px dashed var(--np-line-strong);
  border-radius: var(--np-radius);
  font-size: var(--np-fs-sm);
  color: var(--np-text-3);
}

/* ---------- 卡片 ---------- */
.bundle {
  overflow: hidden;
  padding: 0;
}

.bundle__head {
  display: flex;
  align-items: flex-start;
  gap: 14px;
  padding: 18px 20px 14px;
}

.bundle__mark {
  width: 40px;
  height: 40px;
  flex-shrink: 0;
  border-radius: var(--np-radius-sm);
  display: grid;
  place-items: center;
  font-size: var(--np-fs-lg);
  font-weight: 700;
  color: var(--np-text-1);
  background: var(--np-fill-b);
  border: 1px solid var(--np-line);
}

.bundle__id {
  flex: 1;
  min-width: 0;
}

.bundle__name {
  display: flex;
  align-items: baseline;
  gap: 8px;
  font-size: var(--np-fs-md);
  font-weight: 650;
  color: var(--np-text-1);
  line-height: 1.4;
}

.bundle__ver {
  font-size: var(--np-fs-xs);
  font-weight: 500;
  color: var(--np-text-4);
}

.bundle__summary {
  margin: 4px 0 0;
  font-size: var(--np-fs-sm);
  line-height: 1.65;
  color: var(--np-text-3);
}

/* ---------- 应用列表 ---------- */
.apps {
  padding: 2px 20px 6px;
  border-top: 1px solid var(--np-line);
}

.app {
  display: grid;
  grid-template-columns: 20px 132px minmax(0, 1fr) 74px 44px;
  align-items: center;
  gap: 10px;
  padding: 9px 0;
  border-bottom: 1px dashed var(--np-line);
}

.app:last-child {
  border-bottom: 0;
}

.app:hover .app__name {
  color: var(--np-primary-text);
}

.app__idx {
  font-size: var(--np-fs-xs);
  color: var(--np-text-4);
  text-align: center;
  font-variant-numeric: tabular-nums;
}

.app__name {
  font-size: var(--np-fs-sm);
  font-weight: 600;
  color: var(--np-text-1);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.app__role {
  font-size: var(--np-fs-xs);
  color: var(--np-text-3);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.app__port {
  font-size: var(--np-fs-xs);
  color: var(--np-text-4);
  text-align: right;
}

.app__link {
  font-size: var(--np-fs-xs);
  text-align: right;
  color: var(--np-primary-text);
  text-decoration: none;
}

.app__link:hover {
  text-decoration: underline;
}

.app__link.is-off {
  color: var(--np-text-4);
  cursor: default;
}

/* ---------- 底部操作 ---------- */
.bundle__foot {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 12px 20px;
  border-top: 1px solid var(--np-line);
  background: var(--np-fill-a);
}

.state {
  display: flex;
  align-items: center;
  gap: 10px;
}

.state__text {
  font-size: var(--np-fs-xs);
  color: var(--np-text-3);
  font-variant-numeric: tabular-nums;
}

.state__bar {
  display: block;
  width: 120px;
  height: 4px;
  border-radius: 2px;
  background: var(--np-fill-c);
  overflow: hidden;
}

.state__bar i {
  display: block;
  height: 100%;
  background: var(--np-primary);
  border-radius: 2px;
  transition: width 0.3s ease;
}

.bundle__acts {
  display: flex;
  gap: 8px;
}

.bundle__acts :deep(.el-button) {
  height: 32px;
  padding: 0 14px;
  font-size: var(--np-fs-sm);
}

@media (max-width: 1100px) {
  .app {
    grid-template-columns: 20px 132px minmax(0, 1fr) 44px;
  }
  .app__port {
    display: none;
  }
}

/* ---------- 教程弹窗 ---------- */
.docs {
  max-height: 66vh;
  overflow-y: auto;
  padding-right: 6px;
}
.docs__h2 {
  margin: 4px 0 10px;
  font-size: var(--np-fs-xl);
  color: var(--np-text-1);
}
.docs__h3 {
  margin: 18px 0 8px;
  font-size: var(--np-fs-md);
  color: var(--np-text-1);
}
.docs__h4 {
  margin: 14px 0 6px;
  font-size: var(--np-fs-sm);
  font-weight: 650;
  color: var(--np-text-2);
}
.docs__p {
  margin: 6px 0;
  font-size: var(--np-fs-sm);
  line-height: 1.8;
  color: var(--np-text-2);
}
.docs__li {
  margin: 4px 0 4px 4px;
  font-size: var(--np-fs-sm);
  line-height: 1.8;
  color: var(--np-text-2);
}
.docs__hr {
  margin: 14px 0;
  border: 0;
  border-top: 1px solid var(--np-line);
}
.docs__code {
  margin: 8px 0;
  padding: 10px 12px;
  border-radius: var(--np-radius-sm);
  background: var(--np-code-bg);
  color: var(--np-code-text);
  font-size: var(--np-fs-xs);
  line-height: 1.7;
  overflow-x: auto;
}
.docs__table {
  margin: 8px 0;
  border: 1px solid var(--np-line);
  border-radius: var(--np-radius-sm);
  overflow: hidden;
}
.docs__row {
  display: grid;
  grid-auto-flow: column;
  grid-auto-columns: 1fr;
  gap: 8px;
  padding: 7px 10px;
  font-size: var(--np-fs-xs);
  color: var(--np-text-2);
  border-top: 1px solid var(--np-line);
}
.docs__row:first-child {
  border-top: 0;
}
.docs__row.is-head {
  background: var(--np-fill-b);
  color: var(--np-text-3);
  font-weight: 600;
}
</style>
