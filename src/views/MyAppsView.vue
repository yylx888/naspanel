<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import AppIcon from '@/components/AppIcon.vue'
import StatusDot from '@/components/StatusDot.vue'
import StatCard from '@/components/StatCard.vue'
import Sparkline from '@/components/Sparkline.vue'
import DocPanel from '@/components/DocPanel.vue'
import EmptyState from '@/components/EmptyState.vue'
import { usePanelStore } from '@/stores/panel'
import { openExternal } from '@/services/bridge'
import { APPS } from '@/data/mock'
import type { Instance } from '@/types'

const store = usePanelStore()

const appOf = (key: string) => APPS.find((a) => a.key === key)

const filters = [
  { key: 'all' as const, label: '全部' },
  { key: 'update' as const, label: '可更新' },
  { key: 'running' as const, label: '运行中' },
  { key: 'stopped' as const, label: '已停止' },
  { key: 'error' as const, label: '异常' },
]

const list = computed(() =>
  store.instances.filter((i) => {
    if (store.appsFilter === 'all') return true
    if (store.appsFilter === 'update') return !!i.latestVersion && i.latestVersion !== i.version
    return i.state === store.appsFilter
  }),
)

const stats = computed(() => [
  { label: '运行中', value: store.runningCount, sub: '容器状态正常', tone: 'success' as const, icon: 'CircleCheck' },
  { label: '已停止', value: store.instances.filter((i) => i.state === 'stopped').length, sub: '可一键启动', tone: 'neutral' as const, icon: 'VideoPause' },
  { label: '异常', value: store.errorCount, sub: store.errorCount ? '查看日志定位' : '无异常', tone: 'danger' as const, icon: 'WarningFilled' },
  {
    label: '可更新',
    value: store.updatableCount,
    sub: store.updatableCount ? '有新版本可用' : '已是最新',
    tone: 'warning' as const,
    icon: 'Download',
  },
])

/** 详情抽屉 */
const detail = ref<Instance | null>(null)
const detailOpen = computed({
  get: () => !!detail.value,
  set: (v) => {
    if (!v) detail.value = null
  },
})

const detailApp = computed(() => (detail.value ? appOf(detail.value.appKey) : undefined))

/** 用实例 id 生成稳定的模拟曲线，避免每次渲染跳动 */
function series(seed: string, base: number, amp: number): number[] {
  let h = 0
  for (let i = 0; i < seed.length; i += 1) h = (h * 31 + seed.charCodeAt(i)) % 1000
  return Array.from({ length: 24 }, (_, i) => {
    const v = base + Math.sin((i + h) / 2.2) * amp + (((h + i * 37) % 11) / 11) * amp * 0.6
    return Math.max(0, Number(v.toFixed(2)))
  })
}

const cpuSeries = computed(() => (detail.value ? series(detail.value.id + 'c', detail.value.cpu + 1, 1.6) : []))
const memSeries = computed(() => (detail.value ? series(detail.value.id + 'm', detail.value.memMb / 40 + 2, 1.2) : []))
const netSeries = computed(() => (detail.value ? series(detail.value.id + 'n', 3, 2.2) : []))

/** 日志 */
const logDialog = ref(false)
const logTarget = ref<Instance | null>(null)
const logTitle = ref('日志')
const logText = ref<string[]>([])
const logLoading = ref(false)
const uninstallDialog = ref(false)
const uninstallTarget = ref<Instance | null>(null)
const keepData = ref(true)

async function openLogs(inst: Instance) {
  logTarget.value = inst
  logTitle.value = `${inst.name} · 日志`
  logDialog.value = true
  logLoading.value = true
  logText.value = []
  try {
    const out = await store.fetchLogs(inst)
    logText.value = out.split('\n').filter((l) => l.trim()).slice(-300)
  } catch (e) {
    logText.value = ['读取日志失败：' + (e instanceof Error ? e.message : String(e))]
  } finally {
    logLoading.value = false
  }
}

/** 外部容器（不是本软件装的）也能看日志 */
async function openLogsByName(name: string) {
  logTarget.value = null
  logTitle.value = `${name} · 日志`
  logDialog.value = true
  logLoading.value = true
  logText.value = []
  try {
    const out = await store.fetchLogsByName(name)
    logText.value = out.split('\n').filter((l) => l.trim()).slice(-300)
  } catch (e) {
    logText.value = ['读取日志失败：' + (e instanceof Error ? e.message : String(e))]
  } finally {
    logLoading.value = false
  }
}

function confirmUninstall(inst: Instance) {
  uninstallTarget.value = inst
  keepData.value = true
  uninstallDialog.value = true
}

function doUninstall() {
  if (!uninstallTarget.value) return
  store.uninstall(uninstallTarget.value, keepData.value)
  uninstallDialog.value = false
  detail.value = null
}

function onCommand(cmd: string, inst: Instance) {
  if (cmd === 'logs') openLogs(inst)
  if (cmd === 'restart') store.setState(inst, 'running')
  if (cmd === 'stop') store.setState(inst, 'stopped')
  if (cmd === 'start') store.setState(inst, 'running')
  if (cmd === 'remove') confirmUninstall(inst)
}

// 桌面端：进入页面就拉一次真实容器列表，保证显示的是 NAS 现状
onMounted(async () => {
  try {
    await store.refreshContainers()
  } catch {
    /* 连不上时不打断界面，任务日志里会有原因 */
  }
})
</script>

<template>
  <div>
    <!-- 统计 -->
    <div class="stats">
      <StatCard
        v-for="s in stats"
        :key="s.label"
        :label="s.label"
        :value="s.value"
        :sub="s.sub"
        :tone="s.tone"
        :icon="s.icon"
      />
      <div class="root np-card">
        <div class="root__label">数据根目录</div>
        <div class="root__path np-mono">{{ store.nas.dataRoot }}</div>
        <div class="root__sub">所有应用都装在这块存储卷上</div>
      </div>
    </div>

    <!-- 筛选 -->
    <div class="filter">
      <div class="chips">
        <button
          v-for="f in filters"
          :key="f.key"
          class="chip"
          :class="{ 'is-active': store.appsFilter === f.key }"
          @click="store.appsFilter = f.key"
        >
          {{ f.label }}
          <span v-if="f.key === 'update' && store.updatableCount" class="chip__n">{{ store.updatableCount }}</span>
        </button>
      </div>
      <el-button size="small" type="primary" @click="$router.push('/store')">
        <el-icon style="margin-right: 4px"><Plus /></el-icon>安装新应用
      </el-button>
    </div>

    <!-- 容器卡片 -->
    <div v-if="list.length" class="grid">
      <article
        v-for="inst in list"
        :key="inst.id"
        class="ic np-card np-card--hover"
        :class="{ 'is-error': inst.state === 'error' }"
        @click="detail = inst"
      >
        <div class="ic__head">
          <AppIcon
            :text="appOf(inst.appKey)?.iconText ?? '?'"
            :color="appOf(inst.appKey)?.color ?? '#64748b'"
            :size="40"
          />
          <div class="np-grow">
            <div class="ic__name">{{ inst.name }}</div>
            <div class="ic__state">
              <StatusDot :state="inst.state" />
              <span :class="`txt--${inst.state}`">
                {{ inst.state === 'running' ? '运行中' : inst.state === 'stopped' ? '已停止' : '异常' }}
              </span>
              <span v-if="inst.state === 'running'" class="ic__health">健康</span>
            </div>
          </div>
          <span class="ic__pin">置顶</span>
        </div>

        <div class="ic__uptime">
          <el-icon :size="12"><Timer /></el-icon>
          {{ inst.state === 'running' ? `已运行 ${inst.uptime}` : inst.uptime }}
        </div>

        <div class="ic__metrics">
          <div class="metric">
            <span class="metric__k">CPU</span>
            <span class="metric__v">{{ inst.cpu }}%</span>
          </div>
          <div class="metric">
            <span class="metric__k">内存</span>
            <span class="metric__v">{{ inst.memMb }} MB</span>
          </div>
          <div class="metric">
            <span class="metric__k">端口</span>
            <span class="metric__v np-mono">{{ inst.hostPort }}</span>
          </div>
        </div>

        <div v-if="inst.state === 'error'" class="ic__err">
          <el-icon :size="13"><WarningFilled /></el-icon>
          启动失败，点开看日志
        </div>

        <div v-if="inst.latestVersion" class="ic__update">
          <el-icon :size="13"><Download /></el-icon>
          <span class="np-grow">
            新版本 <b class="np-mono">v{{ inst.latestVersion }}</b>
          </span>
          <el-button size="small" type="warning" plain @click.stop="store.updateApp(inst)">立即更新</el-button>
        </div>

        <div class="ic__foot" @click.stop>
          <el-button
            type="primary"
            size="small"
            :disabled="inst.state !== 'running'"
            @click="openExternal(inst.url)"
          >
            打开网页
          </el-button>
          <el-dropdown trigger="click" @command="(c: string) => onCommand(c, inst)">
            <el-button size="small" text class="ic__more">更多</el-button>
            <template #dropdown>
              <el-dropdown-menu>
                <el-dropdown-item command="logs">日志</el-dropdown-item>
                <el-dropdown-item v-if="inst.state === 'running'" command="restart">重启</el-dropdown-item>
                <el-dropdown-item v-if="inst.state === 'running'" command="stop">停止</el-dropdown-item>
                <el-dropdown-item v-if="inst.state !== 'running'" command="start">启动</el-dropdown-item>
                <el-dropdown-item divided command="remove">卸载</el-dropdown-item>
              </el-dropdown-menu>
            </template>
          </el-dropdown>
        </div>
      </article>
    </div>

    <EmptyState v-else title="这里还没有应用" desc="去应用商店挑一个，装完就能在这里管理">
      <el-button type="primary" @click="$router.push('/store')">去应用商店</el-button>
    </EmptyState>

    <!-- NAS 上已有的其他容器：只读展示，让用户知道"原来就有这些" -->
    <section v-if="store.externalContainers.length" class="ext np-card">
      <div class="ext__head">
        <div class="np-section-title">NAS 上已有的其他容器</div>
        <span class="ext__sub">
          {{ store.externalContainers.length }} 个 · 不是本软件安装的，这里只做查看
        </span>
      </div>
      <el-table :data="store.externalContainers" size="small" max-height="320">
        <el-table-column prop="name" label="容器名" min-width="180" show-overflow-tooltip />
        <el-table-column prop="image" label="镜像" min-width="220" show-overflow-tooltip />
        <el-table-column label="状态" width="120">
          <template #default="{ row }">
            <span class="np-tag" :class="row.state === 'running' ? 'np-tag--success' : ''">
              {{ row.state === 'running' ? '运行中' : row.state }}
            </span>
          </template>
        </el-table-column>
        <el-table-column prop="ports" label="端口" min-width="190" show-overflow-tooltip />
        <el-table-column label="操作" width="90" align="right">
          <template #default="{ row }">
            <el-button text size="small" @click="openLogsByName(row.name)">日志</el-button>
          </template>
        </el-table-column>
      </el-table>
    </section>

    <!-- 详情（居中弹窗，装完不用跳页面就能看教程） -->
    <el-dialog
      v-model="detailOpen"
      width="820px"
      top="7vh"
      align-center
      :show-close="false"
      class="detail-dialog"
    >
      <template #header>
        <div v-if="detail" class="d__head">
          <AppIcon
            :text="appOf(detail.appKey)?.iconText ?? '?'"
            :color="appOf(detail.appKey)?.color ?? '#64748b'"
            :size="46"
          />
          <div class="np-grow">
            <div class="d__name">{{ detail.name }}</div>
            <div class="d__sub">
              <StatusDot :state="detail.state" />
              <span :class="`txt--${detail.state}`">
                {{ detail.state === 'running' ? '运行中' : detail.state === 'stopped' ? '已停止' : '异常' }}
              </span>
            </div>
          </div>
          <button class="d__close" @click="detail = null">
            <el-icon :size="15"><Close /></el-icon>
          </button>
        </div>
      </template>

      <template v-if="detail">
        <div class="d__actions">
          <el-button type="primary" size="small" :disabled="detail.state !== 'running'" @click="openExternal(detail.url)">
            打开网页
          </el-button>
          <el-button size="small" @click="store.setState(detail, detail.state === 'running' ? 'stopped' : 'running')">
            {{ detail.state === 'running' ? '停止' : '启动' }}
          </el-button>
          <el-button size="small" @click="store.setState(detail, 'running')">重启</el-button>
          <el-button size="small" @click="openLogs(detail)">日志</el-button>
          <el-button
            v-if="detail.latestVersion"
            size="small"
            type="warning"
            plain
            @click="store.updateApp(detail)"
          >
            更新到 v{{ detail.latestVersion }}
          </el-button>
          <div class="np-grow" />
          <el-button size="small" type="danger" plain @click="confirmUninstall(detail)">卸载</el-button>
        </div>

        <div class="d__cols">
          <div>
            <div class="np-section-title">实时统计</div>
            <div class="sparks">
              <div class="spark-box">
                <div class="spark-box__head">
                  <span>CPU</span>
                  <b>{{ detail.cpu }}%</b>
                </div>
                <Sparkline :points="cpuSeries" color="#3b82f6" :width="110" :height="30" />
              </div>
              <div class="spark-box">
                <div class="spark-box__head">
                  <span>内存</span>
                  <b>{{ detail.memMb }} MB</b>
                </div>
                <Sparkline :points="memSeries" color="#22c55e" :width="110" :height="30" />
              </div>
              <div class="spark-box">
                <div class="spark-box__head">
                  <span>网络</span>
                  <b>1.0 KB/s</b>
                </div>
                <Sparkline :points="netSeries" color="#22d3ee" :width="110" :height="30" />
              </div>
            </div>

            <div class="np-section-title" style="margin-top: 18px">项目概览</div>
            <div class="kv">
              <div class="kv__row">
                <span>版本</span>
                <b>
                  v{{ detail.version }}
                  <span v-if="detail.latestVersion" class="kv__new">→ v{{ detail.latestVersion }}</span>
                </b>
              </div>
              <div class="kv__row"><span>访问端口</span><b class="np-mono">{{ detail.hostPort }}</b></div>
              <div class="kv__row"><span>运行时长</span><b>{{ detail.uptime }}</b></div>
              <div class="kv__row"><span>镜像</span><b class="np-mono">{{ appOf(detail.appKey)?.key }}:{{ detail.version }}</b></div>
              <div class="kv__row"><span>托管</span><b>由本软件创建</b></div>
            </div>
          </div>

          <div>
            <div class="np-section-title">本地路径映射</div>
            <div class="path">
              <div class="path__row">
                <span class="path__from np-mono">{{ detail.path }}</span>
                <span class="path__arrow"><el-icon :size="12"><Right /></el-icon></span>
                <span class="path__to np-mono">/config</span>
              </div>
              <div class="path__row">
                <span class="path__from np-mono">{{ store.nas.dataRoot }}/media</span>
                <span class="path__arrow"><el-icon :size="12"><Right /></el-icon></span>
                <span class="path__to np-mono">/media</span>
              </div>
            </div>

            <div class="np-section-title" style="margin-top: 18px">使用教程</div>
            <div class="d__doc">
              <DocPanel :app-key="detail.appKey" />
            </div>
          </div>
        </div>
      </template>

      <template #footer>
        <el-button @click="detail = null">关闭</el-button>
      </template>
    </el-dialog>

    <!-- 日志 -->
    <el-dialog v-model="logDialog" :title="logTitle" width="620px">
      <div v-if="logLoading" class="logs-loading">正在读取 docker logs…</div>
      <div v-else class="logs">
        <div v-for="(l, i) in logText" :key="i" class="logs__line">{{ l }}</div>
        <div v-if="!logText.length" class="logs__line">（暂无输出）</div>
      </div>
      <template #footer>
        <span class="np-muted" style="margin-right: auto; font-size: var(--np-fs-xs)">来自 docker logs，最多 200 行</span>
        <el-button @click="logDialog = false">关闭</el-button>
      </template>
    </el-dialog>

    <!-- 卸载确认 -->
    <el-dialog v-model="uninstallDialog" title="卸载应用" width="440px">
      <p style="margin-top: 0">将删除容器 <b class="np-mono">naspanel-{{ uninstallTarget?.appKey }}</b> 与它的网络。</p>
      <el-checkbox v-model="keepData">保留数据目录（推荐）</el-checkbox>
      <p v-if="!keepData" class="uninstall-warn">不保留时数据会移入 .trash，30 天后自动清理，不可恢复。</p>
      <template #footer>
        <el-button @click="uninstallDialog = false">取消</el-button>
        <el-button type="danger" @click="doUninstall">确认卸载</el-button>
      </template>
    </el-dialog>
  </div>
</template>

<style scoped>
.stats {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr)) 1.3fr;
  gap: 10px;
  margin-bottom: 14px;
}
.ext {
  margin-top: 14px;
  padding: 14px 16px 6px;
}
.ext__head {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: 12px;
  margin-bottom: 10px;
}
.ext__head .np-section-title {
  margin-bottom: 0;
}
.ext__sub {
  font-size: var(--np-fs-xs);
  color: var(--np-text-4);
}
.root {
  padding: 14px;
  display: flex;
  flex-direction: column;
  justify-content: center;
}
.root__label {
  font-size: var(--np-fs-xs);
  color: var(--np-text-3);
}
.root__path {
  margin-top: 2px;
  font-size: var(--np-fs-sm);
  color: var(--np-text-2);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.root__sub {
  font-size: var(--np-fs-xs);
  color: var(--np-text-4);
  margin-top: 1px;
}

.filter {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  margin-bottom: 12px;
}
.chips {
  display: flex;
  gap: 6px;
}
.chip {
  height: 26px;
  padding: 0 11px;
  border-radius: 7px;
  border: 1px solid var(--np-line);
  background: var(--np-fill-a);
  color: var(--np-text-3);
  font-size: var(--np-fs-sm);
  font-family: inherit;
  cursor: pointer;
  transition: all 0.15s ease;
}
.chip:hover {
  color: var(--np-text-2);
  background: var(--np-fill-b);
}
.chip.is-active {
  color: var(--np-primary-text);
  background: var(--np-primary-weak);
  border-color: var(--np-primary-line);
}
.chip__n {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-width: 15px;
  height: 15px;
  margin-left: 4px;
  padding: 0 4px;
  border-radius: 8px;
  background: var(--np-warning);
  color: var(--np-on-brand);
  font-size: var(--np-fs-xs);
  font-weight: 600;
}

.grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(248px, 1fr));
  gap: 10px;
}

/* 容器卡片 */
.ic {
  padding: 13px;
  cursor: pointer;
  transition: border-color 0.18s ease, box-shadow 0.18s ease, transform 0.18s ease;
}
.ic:hover {
  border-color: rgba(59, 130, 246, 0.35);
  box-shadow: 0 0 0 1px rgba(59, 130, 246, 0.12), 0 12px 30px rgba(0, 0, 0, 0.45);
  transform: translateY(-1px);
}
.ic.is-error {
  border-color: rgba(239, 68, 68, 0.28);
}
.ic__head {
  display: flex;
  align-items: center;
  gap: 10px;
}
.ic__name {
  font-size: var(--np-fs-md);
  font-weight: 500;
  color: var(--np-text);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.ic__state {
  display: flex;
  align-items: center;
  gap: 6px;
  margin-top: 1px;
  font-size: var(--np-fs-xs);
}
.ic__health {
  color: var(--np-success);
  background: var(--np-success-weak);
  border-radius: 4px;
  padding: 0 4px;
  font-size: var(--np-fs-xs);
}
.ic__pin {
  font-size: var(--np-fs-xs);
  color: var(--np-text-4);
  border: 1px solid var(--np-line);
  border-radius: 4px;
  padding: 1px 5px;
  align-self: flex-start;
}
.txt--running {
  color: var(--np-success-text);
}
.txt--stopped {
  color: var(--np-text-3);
}
.txt--error {
  color: var(--np-danger-text);
}

.ic__uptime {
  display: flex;
  align-items: center;
  gap: 5px;
  margin: 10px 0 8px;
  font-size: var(--np-fs-xs);
  color: var(--np-text-3);
}
.ic__metrics {
  display: flex;
  gap: 16px;
  padding: 8px 10px;
  border-radius: 8px;
  background: var(--np-fill-a);
}
.metric {
  display: flex;
  flex-direction: column;
  gap: 1px;
}
.metric__k {
  font-size: var(--np-fs-xs);
  color: var(--np-text-4);
}
.metric__v {
  font-size: var(--np-fs-xs);
  color: var(--np-text-2);
}
.ic__err {
  display: flex;
  align-items: center;
  gap: 5px;
  margin-top: 8px;
  padding: 5px 8px;
  border-radius: 6px;
  background: var(--np-danger-weak);
  color: var(--np-danger-text);
  font-size: var(--np-fs-xs);
}
/* 更新提醒条 */
.ic__update {
  display: flex;
  align-items: center;
  gap: 6px;
  margin-top: 8px;
  padding: 5px 8px;
  border-radius: 7px;
  background: var(--np-warning-weak);
  color: var(--np-warning-text);
  font-size: var(--np-fs-xs);
}
.ic__update .el-button {
  height: 22px;
  padding: 0 8px;
  font-size: var(--np-fs-xs);
}
.ic__foot {
  display: flex;
  align-items: center;
  gap: 6px;
  margin-top: 10px;
}
.ic__foot .el-button:first-child {
  flex: 1;
}
.ic__more {
  color: var(--np-text-3);
}

/* 详情抽屉 */
.d__head {
  display: flex;
  align-items: center;
  gap: 12px;
}
.d__name {
  font-size: var(--np-fs-lg);
  font-weight: 600;
}
.d__sub {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: var(--np-fs-xs);
  margin-top: 2px;
}
.d__close {
  width: 26px;
  height: 26px;
  border: none;
  border-radius: 7px;
  background: transparent;
  color: var(--np-text-3);
  cursor: pointer;
  display: flex;
  align-items: center;
  justify-content: center;
}
.d__close:hover {
  background: var(--np-fill-b);
  color: var(--np-text);
}
.d__actions {
  display: flex;
  gap: 6px;
  margin-bottom: 16px;
}
.d__actions .el-button {
  margin-left: 0;
}
.d__cols {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 22px;
}
.d__doc {
  max-height: 300px;
  overflow-y: auto;
  padding-right: 6px;
}
.d__section {
  margin-top: 18px;
}
.sparks {
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  gap: 8px;
}
.spark-box {
  border: 1px solid var(--np-line);
  border-radius: 8px;
  padding: 8px;
  background: var(--np-fill-a);
}
.spark-box__head {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  font-size: var(--np-fs-xs);
  color: var(--np-text-4);
  margin-bottom: 4px;
}
.spark-box__head b {
  font-size: var(--np-fs-xs);
  color: var(--np-text-2);
  font-weight: 600;
}
.kv {
  border: 1px solid var(--np-line);
  border-radius: 8px;
  overflow: hidden;
}
.kv__row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 7px 11px;
  font-size: var(--np-fs-xs);
}
.kv__row:not(:last-child) {
  border-bottom: 1px solid var(--np-line);
}
.kv__row span {
  color: var(--np-text-3);
}
.kv__row b {
  font-weight: 500;
  color: var(--np-text-2);
  max-width: 62%;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.kv__new {
  color: var(--np-warning-text);
  margin-left: 4px;
}
.path {
  display: flex;
  flex-direction: column;
  gap: 6px;
}
.path__row {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 7px 10px;
  border-radius: 7px;
  background: var(--np-fill-a);
  font-size: var(--np-fs-xs);
}
.path__from {
  flex: 1;
  color: var(--np-text-2);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.path__arrow {
  color: var(--np-text-4);
}
.path__to {
  color: var(--np-primary);
}

.logs {
  background: var(--np-code-bg);
  border: 1px solid var(--np-line);
  border-radius: 8px;
  padding: 10px 12px;
  max-height: 320px;
  overflow: auto;
  font-family: 'Cascadia Mono', Consolas, monospace;
  font-size: var(--np-fs-xs);
  line-height: 1.85;
  color: var(--np-code-text);
}
.logs-loading {
  padding: 24px;
  text-align: center;
  font-size: var(--np-fs-sm);
  color: var(--np-text-3);
}
.logs__line {
  white-space: pre-wrap;
}
.uninstall-warn {
  margin: 8px 0 0;
  font-size: var(--np-fs-xs);
  color: var(--np-danger-text);
}
</style>
