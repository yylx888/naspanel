<script setup lang="ts">
import { computed, reactive, ref, watch } from 'vue'
import { ElMessage } from 'element-plus'
import AppIcon from '@/components/AppIcon.vue'
import DocPanel from '@/components/DocPanel.vue'
import { usePanelStore } from '@/stores/panel'
import { openExternal, checkPorts, isDesktop, probeNas } from '@/services/bridge'
import type { AppDef, ProbeResult } from '@/types'

const props = defineProps<{ modelValue: boolean; app: AppDef | null }>()
const emit = defineEmits<{
  (e: 'update:modelValue', v: boolean): void
  (e: 'installed', app: AppDef): void
}>()

const store = usePanelStore()

/** 已占用端口：NAS 上真实监听的 + docker 已发布的 + 已装应用的宿主端口 */
const remoteTaken = ref<number[]>([])
const usedPorts = computed(() =>
  Array.from(new Set([22, 10000, ...remoteTaken.value, ...store.instances.map((i) => i.hostPort)])),
)
/** 打开安装弹窗时真实探测一次 NAS（架构/内存/Docker/空闲空间） */
const host = ref<ProbeResult | null>(null)
const probing = ref(false)
const probeError = ref('')

const tab = ref<'install' | 'docs'>('install')
const form = reactive({ dataRoot: '', hostPort: 0, env: {} as Record<string, string>, files: {} as Record<string, string> })
const checking = ref(false)
const checked = ref(false)
const portNotice = ref('')

const open = computed({
  get: () => props.modelValue,
  set: (v) => emit('update:modelValue', v),
})

const installedInstance = computed(() =>
  props.app ? store.instances.find((i) => i.appKey === props.app?.key) : undefined,
)

/** 生成安装期密钥：base64-32（32 字节随机） */
function genSecret(kind: string): string {
  if (kind !== 'base64-32') return ''
  const buf = new Uint8Array(32)
  crypto.getRandomValues(buf)
  let bin = ''
  for (const b of buf) bin += String.fromCharCode(b)
  return 'base64:' + btoa(bin)
}

function nextFreePort(from: number): number {
  let p = from
  while (usedPorts.value.includes(p)) p += 1
  return p
}

/** 拉一次 NAS 上真实的端口占用，冲突就顺手顺延 */
async function refreshPorts() {
  remoteTaken.value = []
  if (!isDesktop() || !store.nas.password) return
  try {
    const r = await checkPorts(store.nas)
    remoteTaken.value = Array.from(new Set([...r.listening, ...r.dockerPorts]))
    if (form.hostPort && usedPorts.value.includes(form.hostPort)) {
      const free = nextFreePort(form.hostPort)
      portNotice.value = `${form.hostPort} 已被 NAS 占用，已自动改为 ${free}`
      form.hostPort = free
    }
  } catch {
    /* 探测失败就退回本地已知端口，不阻断安装 */
  }
}

watch(
  () => props.app,
  (app) => {
    if (!app) return
    tab.value = 'install'
    form.dataRoot = `${store.nas.dataRoot}/${app.key}`
    const wanted = app.ports[0].host
    const free = nextFreePort(wanted)
    form.hostPort = free
    portNotice.value = free !== wanted ? `${wanted} 已被占用，已自动改为 ${free}（可手动修改）` : ''
    form.env = Object.fromEntries(
      app.env.map((e) => [e.key, !e.value && e.generate ? genSecret(e.generate) : e.value]),
    )
    form.files = {}
    checked.value = false
    void runProbe().then(() => refreshPorts())
  },
  { immediate: true },
)

watch(
  () => form.hostPort,
  (p) => {
    if (!props.app || !p) return
    if (usedPorts.value.includes(p)) {
      const free = nextFreePort(p)
      portNotice.value = `${p} 已被占用，已自动改为 ${free}`
      form.hostPort = free
    } else {
      portNotice.value = ''
    }
  },
)

/** 数据目录所在卷的空闲空间（取路径前缀匹配的卷，取不到就用最大空闲卷） */
const freeDiskGb = computed(() => {
  const vols = host.value?.storageVolumes ?? []
  if (!vols.length) return 0
  const root = form.dataRoot || ''
  const hit = vols.find((v) => root.startsWith(v.path))
  if (hit) return hit.freeGb
  return Math.max(...vols.map((v) => v.freeGb))
})
const diskOk = computed(
  () => !!host.value && (props.app?.requirements.diskGb ?? 0) <= freeDiskGb.value,
)
const memOk = computed(
  () => !!host.value && (props.app?.requirements.memMb ?? 0) / 1024 <= (host.value?.memGb ?? 0),
)
const archOk = computed(() => {
  if (!host.value) return false
  return (props.app?.arch ?? []).includes(host.value.arch)
})
const dockerOk = computed(
  () => !!host.value && host.value.dockerVersion !== '未安装' && host.value.compose !== 'none',
)
const portOk = computed(() => !!form.hostPort && !remoteTaken.value.includes(form.hostPort))
const allOk = computed(() => diskOk.value && memOk.value && archOk.value && dockerOk.value && portOk.value)
const requiredMissing = computed(() =>
  (props.app?.env ?? []).filter((e) =>
    e.required ? !(e.file ? form.files[e.key] : String(form.env[e.key] ?? '').trim()) : false,
  ),
)
const gated = computed(() => props.app?.tier === 'plus' && !store.isPlus)

async function runProbe() {
  if (!isDesktop() || !store.nas.ip) {
    probeError.value = '未连接 NAS，无法自检'
    return
  }
  probing.value = true
  probeError.value = ''
  try {
    const r = await probeNas({ ...store.nas })
    host.value = r
    store.applyProbe(r)
  } catch (e) {
    host.value = null
    probeError.value = e instanceof Error ? e.message : String(e)
  } finally {
    probing.value = false
  }
}

async function doCheck() {
  checking.value = true
  checked.value = false
  try {
    await runProbe()
    await refreshPorts()
  } finally {
    checking.value = false
    checked.value = allOk.value
  }
}

function fileLimitKb(key: string): number {
  const e = (props.app?.env ?? []).find((x) => x.key === key)
  return e?.fileMaxKb ?? 1024
}

function onPickFile(key: string, ev: Event) {
  const input = ev.target as HTMLInputElement
  const f = input.files?.[0]
  if (!f) return
  const limit = fileLimitKb(key)
  if (f.size > limit * 1024) {
    ElMessage.error(`文件超过 ${limit}KB 限制，请先压缩或裁剪`)
    input.value = ''
    form.files[key] = ''
    return
  }
  const reader = new FileReader()
  reader.onload = () => {
    form.files[key] = String(reader.result ?? '')
  }
  reader.readAsText(f)
}

function install() {
  if (!props.app) return
  if (!allOk.value) {
    ElMessage.warning('安装前检查未通过，请先处理红色项')
    return
  }
  if (requiredMissing.value.length) {
    ElMessage.warning(`请先填写必填参数：${requiredMissing.value.map((e) => e.label).join('、')}`)
    return
  }
  const files = (props.app.env ?? [])
    .filter((e) => e.file && e.uploadPath && form.files[e.key])
    .map((e) => ({ path: e.uploadPath as string, content: form.files[e.key] }))
  store.install(props.app, {
    hostPort: form.hostPort,
    dataRoot: form.dataRoot,
    env: { ...form.env },
    files,
  })
  emit('installed', props.app)
  open.value = false
}
</script>

<template>
  <el-dialog
    v-model="open"
    :show-close="false"
    width="720px"
    top="6vh"
    align-center
    class="install-dialog"
  >
    <template #header>
      <div v-if="app" class="dlg__head">
        <AppIcon :text="app.iconText" :color="app.color" :size="44" :src="app.icon" />
        <div class="np-grow">
          <div class="dlg__name">
            {{ app.name }}
            <span v-if="app.tier === 'plus'" class="np-tag np-tag--plus">Plus</span>
            <span v-if="installedInstance" class="np-tag np-tag--success">已安装</span>
          </div>
          <div class="dlg__meta">{{ app.category }} · v{{ app.version }} · {{ app.arch.join(' / ') }}</div>
        </div>
        <el-button text circle @click="open = false">
          <el-icon :size="16"><Close /></el-icon>
        </el-button>
      </div>
    </template>

    <template v-if="app">
      <el-tabs v-model="tab" class="dlg__tabs">
        <!-- 安装 -->
        <el-tab-pane label="安装配置" name="install">
          <p class="dlg__summary">{{ app.summary }}</p>

          <div v-if="installedInstance" class="d__installed">
            <el-icon :size="15"><CircleCheck /></el-icon>
            <span class="np-grow">
              已安装在 <b class="np-mono">{{ installedInstance.path }}</b> · 端口 {{ installedInstance.hostPort }}
            </span>
            <el-button size="small" type="primary" @click="openExternal(installedInstance.url)">打开网页</el-button>
          </div>

          <div v-if="installedInstance?.latestVersion" class="d__update">
            <el-icon :size="15"><Download /></el-icon>
            <span class="np-grow">
              仓库有新版本 <b class="np-mono">v{{ installedInstance.latestVersion }}</b>
              （当前 v{{ installedInstance.version }}）
            </span>
            <el-button size="small" type="primary" @click="store.updateApp(installedInstance!)">
              立即更新
            </el-button>
          </div>

          <div v-else-if="gated" class="d__gate">
            <div class="d__gate-title"><el-icon :size="15"><Star /></el-icon>Plus 会员内容</div>
            <p>这个应用属于 Plus 进阶模板库。基础版可以安装全部基础模板，进阶应用与套件需要 Plus。</p>
            <el-button type="primary" size="default">了解 Plus</el-button>
          </div>

          <template v-else>
            <div class="d__grid">
              <div>
                <div class="d__label">安装位置</div>
                <el-input v-model="form.dataRoot" class="d__path" />
                <div class="d__hint">建议保持默认。目录必须在这一块存储卷上，剩余 {{ host ? freeDiskGb : '—' }}GB。</div>
              </div>
              <div>
                <div class="d__label">访问端口</div>
                <div class="np-row np-gap-8">
                  <el-input-number v-model="form.hostPort" :min="1" :max="65535" :controls="false" style="width: 130px" />
                  <span class="np-tag" :class="portOk ? 'np-tag--success' : 'np-tag--danger'">{{ portOk ? '可用' : '冲突' }}</span>
                </div>
                <div v-if="portNotice" class="d__notice">{{ portNotice }}</div>
                <div class="d__hint">装好后用 http://{{ store.nas.ip }}:{{ form.hostPort }} 访问。</div>
              </div>
            </div>

            <template v-if="app.env.length">
              <div
                v-if="app.containers && app.containers.length > 1"
                class="d__label"
                style="margin-top: 16px"
              >
                包含容器（{{ app.containers.length }} 个）
              </div>
              <div v-if="app.containers && app.containers.length > 1" class="d__containers">
                <div v-for="c in app.containers" :key="c.name" class="d__container">
                  <span class="d__container-name">{{ c.name }}</span>
                  <span class="d__container-img">{{ c.image }}</span>
                  <span class="d__container-ports">
                    {{ c.ports.length ? c.ports.map((p) => `${p.host}→${p.container}`).join('，') : '无端口' }}
                  </span>
                </div>
              </div>

              <div class="d__label" style="margin-top: 16px">参数</div>
              <div class="d__envs">
                <div v-for="e in app.env" :key="e.key" class="d__env">
                  <span class="d__env-key">
                    {{ e.label }}<span v-if="e.required" class="d__req">*</span>
                  </span>
                  <div v-if="e.file" class="d__file-wrap">
                    <input
                      type="file"
                      class="d__file"
                      :accept="e.accept || undefined"
                      @change="onPickFile(e.key, $event)"
                    />
                    <span class="d__file-hint">
                      ≤ {{ e.fileMaxKb ?? 1024 }}KB{{ e.accept ? `，支持 ${e.accept}` : '' }}
                    </span>
                  </div>
                  <el-input
                    v-else
                    v-model="form.env[e.key]"
                    size="small"
                    style="max-width: 190px"
                    :placeholder="e.required ? '必填' : ''"
                  />
                </div>
              </div>
            </template>

            <div class="d__check">
              <div class="d__check-head">
                <span>安装前检查</span>
                <el-button size="small" text type="primary" :loading="checking || probing" @click="doCheck">
                  {{ checked ? '重新检查' : '立即检查' }}
                </el-button>
                <span v-if="checked && allOk" class="np-tag np-tag--success">已通过</span>
                <span v-else-if="checked" class="np-tag np-tag--danger">未通过</span>
              </div>
              <div v-if="probeError" class="d__check-row">
                <el-icon :size="14" color="var(--np-danger)"><CircleClose /></el-icon>
                自检失败：{{ probeError }}
              </div>
              <div class="d__check-row">
                <el-icon :size="14" :color="diskOk ? 'var(--np-success)' : 'var(--np-danger)'"><CircleCheck /></el-icon>
                磁盘空间：需 {{ app.requirements.diskGb }}GB，可用 {{ host ? freeDiskGb : '—' }}GB
                <span v-if="!host" class="d__check-hint">（未探测）</span>
              </div>
              <div class="d__check-row">
                <el-icon :size="14" :color="memOk ? 'var(--np-success)' : 'var(--np-danger)'"><CircleCheck /></el-icon>
                内存：需 {{ app.requirements.memMb }}MB，可用 {{ host ? host.memGb * 1024 + 'MB' : '—' }}
              </div>
              <div class="d__check-row">
                <el-icon :size="14" :color="archOk ? 'var(--np-success)' : 'var(--np-danger)'"><CircleCheck /></el-icon>
                <template v-if="host">
                  架构：NAS {{ host.arch }}，模板支持 {{ app.arch.join(' / ') }}
                  <span v-if="!archOk" class="d__check-hint">（不匹配，不能安装）</span>
                </template>
                <template v-else>架构：未探测</template>
              </div>
              <div class="d__check-row">
                <el-icon :size="14" :color="dockerOk ? 'var(--np-success)' : 'var(--np-danger)'"><CircleCheck /></el-icon>
                <template v-if="host">
                  运行依赖：Docker {{ host.dockerVersion }} · compose {{ host.compose === 'none' ? '缺失' : host.compose }}
                </template>
                <template v-else>运行依赖：未探测</template>
              </div>
              <div class="d__check-row">
                <el-icon :size="14" :color="portOk ? 'var(--np-success)' : 'var(--np-danger)'"><CircleCheck /></el-icon>
                <template v-if="remoteTaken.length">
                  端口预检：已核对 NAS 上 {{ remoteTaken.length }} 个已占端口，{{ portOk ? '当前端口可用' : '当前端口冲突' }}
                </template>
                <template v-else>端口预检：未取到 NAS 端口，按本软件已装应用判断</template>
              </div>
            </div>
          </template>
        </el-tab-pane>

        <!-- 教程：装之前就能看，不用关弹窗 -->
        <el-tab-pane label="使用教程" name="docs">
          <DocPanel :app-key="app.key" />
        </el-tab-pane>
      </el-tabs>
    </template>

    <template #footer>
      <div class="dlg__foot">
        <el-button @click="open = false">取消</el-button>
        <el-button v-if="installedInstance" @click="$router.push('/apps')">去管理</el-button>
        <el-button v-else-if="!gated" type="primary" :disabled="!allOk" @click="install">开始安装</el-button>
      </div>
    </template>
  </el-dialog>
</template>

<style scoped>
.dlg__head {
  display: flex;
  align-items: center;
  gap: 12px;
}
.dlg__name {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: var(--np-fs-xl);
  font-weight: 600;
  color: var(--np-text);
}
.dlg__meta {
  font-size: var(--np-fs-sm);
  color: var(--np-text-3);
  margin-top: 2px;
}
.dlg__summary {
  margin: 0 0 16px;
  font-size: var(--np-fs-md);
  line-height: 1.7;
  color: var(--np-text-2);
}
.dlg__tabs :deep(.el-tabs__header) {
  margin-bottom: 16px;
}
.dlg__tabs :deep(.el-tabs__item) {
  font-size: var(--np-fs-md);
  height: 36px;
}
.dlg__foot {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
}

.d__grid {
  display: grid;
  grid-template-columns: 1.6fr 1fr;
  gap: 18px;
}
.d__label {
  font-size: var(--np-fs-sm);
  font-weight: 600;
  color: var(--np-text-2);
  margin-bottom: 6px;
}
.d__hint {
  margin-top: 6px;
  font-size: var(--np-fs-xs);
  line-height: 1.6;
  color: var(--np-text-3);
}
.d__path :deep(.el-input__inner) {
  font-family: 'Cascadia Mono', Consolas, monospace;
  font-size: var(--np-fs-sm);
}
.d__notice {
  margin-top: 8px;
  padding: 6px 9px;
  border-radius: 7px;
  background: var(--np-warning-weak);
  color: var(--np-warning-text);
  font-size: var(--np-fs-xs);
  line-height: 1.55;
}
.d__envs {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 8px 18px;
}
.d__env {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
}
.d__env-key {
  font-size: var(--np-fs-sm);
  color: var(--np-text-2);
}
.d__check {
  margin-top: 16px;
  padding: 12px 14px;
  border-radius: 10px;
  background: var(--np-fill-a);
  border: 1px solid var(--np-line);
}
.d__check-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  font-size: var(--np-fs-sm);
  font-weight: 600;
  color: var(--np-text-2);
  margin-bottom: 8px;
}
.d__file-wrap {
  display: flex;
  flex-direction: column;
  gap: 2px;
  max-width: 220px;
}

.d__file {
  font-size: 12px;
  color: var(--np-text-2);
  max-width: 220px;
}

.d__file-hint {
  font-size: 11px;
  color: var(--np-text-3);
}

.d__containers {
  display: flex;
  flex-direction: column;
  gap: 6px;
  margin-top: 6px;
}

.d__container {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 6px 8px;
  border-radius: 8px;
  background: var(--np-fill-2);
  font-size: 12px;
}

.d__container-name {
  color: var(--np-text);
  font-weight: 600;
  min-width: 64px;
}

.d__container-img {
  color: var(--np-text-2);
  flex: 1;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.d__container-ports {
  color: var(--np-text-3);
  font-variant-numeric: tabular-nums;
}

.d__req {
  color: var(--np-danger);
  margin-left: 2px;
}

.d__check-row {
  display: flex;
  align-items: center;
  gap: 7px;
  font-size: var(--np-fs-sm);
  color: var(--np-text-2);
  padding: 2px 0;
}
.d__gate {
  padding: 16px;
  border-radius: 12px;
  background: linear-gradient(160deg, var(--np-plus-weak), transparent);
  border: 1px solid var(--np-plus-weak);
}
.d__gate-title {
  display: flex;
  align-items: center;
  gap: 6px;
  font-weight: 600;
  color: var(--np-plus);
  font-size: var(--np-fs-lg);
}
.d__gate p {
  margin: 8px 0 14px;
  font-size: var(--np-fs-sm);
  line-height: 1.7;
  color: var(--np-text-2);
}
.d__installed {
  padding: 12px 14px;
  border-radius: 10px;
  background: var(--np-success-weak);
  color: var(--np-success-text);
  font-size: var(--np-fs-sm);
  display: flex;
  align-items: center;
  gap: 8px;
}
.d__installed b {
  font-weight: 600;
}
.d__update {
  margin-top: 10px;
  padding: 10px 14px;
  border-radius: 10px;
  background: var(--np-warning-weak);
  color: var(--np-warning-text);
  font-size: var(--np-fs-sm);
  display: flex;
  align-items: center;
  gap: 8px;
}
.d__update b {
  font-weight: 600;
}
</style>
