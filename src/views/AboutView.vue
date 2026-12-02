<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { ElMessage } from 'element-plus'
import PageHeader from '@/components/PageHeader.vue'
import { openExternal, isDesktop } from '@/services/bridge'

const APP_NAME = 'NasPanel'
const current = ref('0.1.0')
const checking = ref(false)
const installing = ref(false)
const progress = ref(0)
const latest = ref<string | null>(null)
const notes = ref('')
const downloadUrl = ref<string | null>(null)
const updatedAt = ref<string>('')
const timeline = ref<TimelineItem[]>([])
const qrBroken = ref(false)
/** updater 返回的更新对象（有可用更新时才有） */
let pending: any = null

interface TimelineItem {
  version: string
  date: string
  items: string[]
}

const FALLBACK_TIMELINE: TimelineItem[] = [
  {
    version: '0.1.1',
    date: '2026-12-03',
    items: ['客户端内置自动更新：检查到新版本可一键下载并安装', '启动时静默检查更新', '侧边栏底部显示当前版本号'],
  },
  {
    version: '0.1.0',
    date: '2026-12-02',
    items: [
      '应用商店 120+ Docker 模板，端口冲突自动顺延',
      '套件编排：影音一条龙、家庭数据、数据守护',
      '备份迁移与内网穿透配置',
      '厂商 skill（极空间 / 飞牛）自动升级',
      '深色 / 浅色双主题',
    ],
  },
]

function cmp(a: string, b: string): number {
  const pa = a.split('.').map((x) => parseInt(x, 10) || 0)
  const pb = b.split('.').map((x) => parseInt(x, 10) || 0)
  for (let i = 0; i < Math.max(pa.length, pb.length); i += 1) {
    const d = (pa[i] || 0) - (pb[i] || 0)
    if (d !== 0) return d
  }
  return 0
}

const hasUpdate = computed(() => !!latest.value && cmp(latest.value, current.value) > 0)

async function readLocalVersion() {
  if (!isDesktop()) return
  try {
    const { getVersion } = await import('@tauri-apps/api/app')
    current.value = await getVersion()
  } catch {
    /* 保持内置版本 */
  }
}

/** 更新来源：updater 插件的 latest.json（带签名校验）；失败时退回官网 version.json 的展示数据 */
async function checkUpdate(silent = false) {
  checking.value = true
  try {
    if (isDesktop()) {
      const { check } = await import('@tauri-apps/plugin-updater')
      const up = await check()
      pending = up
      if (up?.available) {
        latest.value = up.version
        notes.value = up.body || ''
        if (!silent) ElMessage.success(`发现新版本 ${up.version}`)
        return
      }
    }
    // 没有更新（或浏览器环境）：拉官网版本信息，用于显示版本与时间轴
    const res = await fetch(`https://naspanel.online/client/version.json?t=${Date.now()}`, { cache: 'no-store' })
    if (res.ok) {
      const j = await res.json()
      if (j.version) latest.value = j.version
      updatedAt.value = j.updatedAt || ''
      downloadUrl.value = j.download ? `https://naspanel.online${j.download}` : null
      if (Array.isArray(j.timeline) && j.timeline.length) {
        timeline.value = j.timeline
        const mine = j.timeline.find((t: TimelineItem) => t.version === current.value)
        if (mine) notes.value = (mine.items || []).join('\n')
      }
    }
    if (!silent) ElMessage.info('已经是最新版本')
  } catch (e) {
    if (!silent) ElMessage.error(`检查更新失败：${e instanceof Error ? e.message : String(e)}`)
  } finally {
    checking.value = false
  }
}

/** 应用内下载 + 安装 + 重启（安装版）；绿色版或失败时回退到官网下载 */
async function applyUpdate() {
  if (!pending?.available) {
    if (downloadUrl.value) void openExternal(downloadUrl.value)
    return
  }
  installing.value = true
  progress.value = 0
  try {
    let total = 0
    let done = 0
    await pending.downloadAndInstall((ev: any) => {
      if (ev.event === 'Started') total = ev.data.contentLength || 0
      if (ev.event === 'Progress') {
        done += ev.data.chunkLength || 0
        progress.value = total ? Math.min(99, Math.round((done / total) * 100)) : 0
      }
      if (ev.event === 'Finished') progress.value = 100
    })
    ElMessage.success('安装完成，正在重启…')
    const { relaunch } = await import('@tauri-apps/plugin-process')
    await relaunch()
  } catch (e) {
    installing.value = false
    ElMessage.error(`自动更新失败：${e instanceof Error ? e.message : String(e)}`)
    if (downloadUrl.value) {
      ElMessage.info('已为你打开官网下载页，可手动安装')
      void openExternal(downloadUrl.value)
    }
  }
}

onMounted(async () => {
  await readLocalVersion()
  timeline.value = FALLBACK_TIMELINE
  await checkUpdate(true)
  // 静默检查若拿到更新，页面上的按钮会变成「立即更新」
})
</script>

<template>
  <div>
    <PageHeader title="关于与更新" subtitle="版本信息、更新记录与反馈渠道" />

    <section class="np-card about">
      <div class="about__mark">N</div>
      <div class="about__id">
        <div class="about__name">
          {{ APP_NAME }}
          <span class="np-mono about__ver">v{{ current }}</span>
        </div>
        <div class="about__sub">
          NAS 应用管理工具 · Windows 桌面端<span v-if="updatedAt"> · 最近更新 {{ updatedAt }}</span>
        </div>
      </div>
      <div class="about__acts">
        <el-button :loading="checking" :disabled="installing" @click="checkUpdate(false)">检查更新</el-button>
        <el-button v-if="hasUpdate" type="primary" :loading="installing" @click="applyUpdate">
          {{ installing ? `更新中 ${progress}%` : `立即更新到 ${latest}` }}
        </el-button>
      </div>
    </section>

    <section v-if="hasUpdate" class="np-card update">
      <div class="update__title">发现新版本 {{ latest }}</div>
      <div class="update__sub">当前 v{{ current }}，可一键下载并安装，安装完自动重启。</div>
      <ul v-if="notes" class="update__notes">
        <li v-for="(line, i) in notes.split('\n').filter(Boolean)" :key="i">{{ line }}</li>
      </ul>
      <el-progress v-if="installing" :percentage="progress" :stroke-width="6" style="margin-top: 12px" />
    </section>

    <div class="grid">
      <section class="np-card qr">
        <div class="qr__title">微信交流群</div>
        <div class="qr__box">
          <img
            v-if="!qrBroken"
            src="https://naspanel.online/client/wechat-group.png"
            alt="微信群二维码"
            class="qr__img"
            @error="qrBroken = true"
          />
          <div v-else class="qr__empty">
            二维码待上传<br /><span>（放到官网 /client/wechat-group.png 即可显示）</span>
          </div>
        </div>
        <div class="qr__tip">扫码进群，反馈问题、提模板需求。</div>
      </section>

      <section class="np-card timeline">
        <div class="timeline__title">更新记录</div>
        <div v-for="t in timeline" :key="t.version" class="tl">
          <div class="tl__dot" />
          <div class="tl__body">
            <div class="tl__head">
              <span class="tl__ver">v{{ t.version }}</span>
              <span class="tl__date">{{ t.date }}</span>
            </div>
            <ul class="tl__items">
              <li v-for="(it, i) in t.items" :key="i">{{ it }}</li>
            </ul>
          </div>
        </div>
      </section>
    </div>
  </div>
</template>

<style scoped>
.about {
  display: flex;
  align-items: center;
  gap: 16px;
  padding: 20px;
  margin-bottom: 14px;
}
.about__mark {
  width: 52px;
  height: 52px;
  border-radius: 14px;
  display: grid;
  place-items: center;
  font-size: 22px;
  font-weight: 700;
  color: var(--np-on-brand);
  background: linear-gradient(135deg, #2563eb, #7c3aed);
}
.about__id {
  flex: 1;
  min-width: 0;
}
.about__name {
  display: flex;
  align-items: baseline;
  gap: 10px;
  font-size: var(--np-fs-lg);
  font-weight: 650;
  color: var(--np-text-1);
}
.about__ver {
  font-size: var(--np-fs-sm);
  font-weight: 500;
  color: var(--np-text-3);
}
.about__sub {
  margin-top: 4px;
  font-size: var(--np-fs-xs);
  color: var(--np-text-3);
}
.about__acts {
  display: flex;
  gap: 8px;
}
.update {
  padding: 16px 18px;
  margin-bottom: 14px;
  border-color: var(--np-primary-weak);
}
.update__title {
  font-weight: 650;
  color: var(--np-primary-text);
}
.update__sub {
  margin-top: 4px;
  font-size: var(--np-fs-xs);
  color: var(--np-text-3);
}
.update__notes {
  margin: 8px 0 0;
  padding-left: 18px;
  font-size: var(--np-fs-sm);
  color: var(--np-text-3);
  line-height: 1.8;
}
.grid {
  display: grid;
  grid-template-columns: 260px minmax(0, 1fr);
  gap: 14px;
  align-items: start;
}
.qr {
  padding: 18px;
  text-align: center;
}
.qr__title {
  font-size: var(--np-fs-sm);
  font-weight: 650;
  color: var(--np-text-1);
  margin-bottom: 12px;
}
.qr__box {
  display: grid;
  place-items: center;
  min-height: 180px;
  border: 1px dashed var(--np-line-strong);
  border-radius: var(--np-radius-sm);
  background: var(--np-fill-a);
}
.qr__img {
  width: 100%;
  max-width: 200px;
  border-radius: 8px;
}
.qr__empty {
  font-size: var(--np-fs-xs);
  color: var(--np-text-4);
  line-height: 1.9;
}
.qr__tip {
  margin-top: 10px;
  font-size: var(--np-fs-xs);
  color: var(--np-text-3);
}
.timeline {
  padding: 18px 20px;
}
.timeline__title {
  font-size: var(--np-fs-sm);
  font-weight: 650;
  color: var(--np-text-1);
  margin-bottom: 14px;
}
.tl {
  display: flex;
  gap: 12px;
  position: relative;
  padding-bottom: 18px;
}
.tl:not(:last-child)::before {
  content: '';
  position: absolute;
  left: 5px;
  top: 14px;
  bottom: 0;
  width: 1px;
  background: var(--np-line);
}
.tl__dot {
  width: 11px;
  height: 11px;
  margin-top: 5px;
  border-radius: 50%;
  background: var(--np-primary);
  flex-shrink: 0;
}
.tl__head {
  display: flex;
  align-items: baseline;
  gap: 10px;
}
.tl__ver {
  font-weight: 650;
  color: var(--np-text-1);
}
.tl__date {
  font-size: var(--np-fs-xs);
  color: var(--np-text-4);
}
.tl__items {
  margin: 6px 0 0;
  padding-left: 18px;
  color: var(--np-text-3);
  font-size: var(--np-fs-sm);
  line-height: 1.85;
}
@media (max-width: 900px) {
  .grid {
    grid-template-columns: 1fr;
  }
}
</style>
