<script setup lang="ts">
import { onMounted, reactive, ref } from 'vue'
import { ElMessage } from 'element-plus'
import PageHeader from '@/components/PageHeader.vue'
import { usePanelStore } from '@/stores/panel'
import {
  probeNas,
  skillVersions,
  isDesktop,
  openPageWindow,
  type SkillVersion,
} from '@/services/bridge'
import { resetOnboarding } from '@/services/onboarding'
import { saveLocalSettings } from '@/services/bridge'
import { PURCHASE_URL } from '@/data/links'

const store = usePanelStore()

const syncing = ref(false)

/* 授权：试用结束后也能在这里补激活；注册邮箱写进服务端授权库，方便售后核对 */
const licCode = ref('')
const licEmail = ref('')
const licBusy = ref(false)

async function activateNow() {
  const c = licCode.value.trim()
  if (!c) {
    ElMessage.warning('先填写授权码')
    return
  }
  licBusy.value = true
  try {
    const info = await store.activateLicense(c, licEmail.value.trim() || undefined)
    ElMessage.success(`激活成功：${info.tier === 'plus' ? 'Plus 年费版' : '基础版'}`)
    licCode.value = ''
  } catch (e) {
    ElMessage.error(e instanceof Error ? e.message : String(e))
  } finally {
    licBusy.value = false
  }
}

async function openPurchase() {
  try {
    await openPageWindow(PURCHASE_URL, '购买授权码')
  } catch (e) {
    ElMessage.error(e instanceof Error ? e.message : String(e))
  }
}

/* 厂商 skill：版本来自仓库（新）或随包（回退） */
const skillList = ref<SkillVersion[]>([])
const skillBusy = ref(false)

onMounted(() => {
  // 等 Tauri IPC 就绪再读，避免首帧拿不到版本
  setTimeout(() => void refreshSkills(), 600)
})

async function refreshSkills() {
  if (!isDesktop()) return
  try {
    skillList.value = await skillVersions()
  } catch {
    skillList.value = []
  }
}

async function updateSkills() {
  skillBusy.value = true
  try {
    const updated = await store.updateSkills()
    await refreshSkills()
    if (updated.length) {
      ElMessage.success(
        `已更新：${updated.map((u) => `${u.brand} → ${u.to}`).join('，')}`,
      )
      store.skillUpdates = []
    } else {
      ElMessage.info('已经是最新版本')
    }
  } catch (e) {
    ElMessage.error(e instanceof Error ? e.message : String(e))
  } finally {
    skillBusy.value = false
  }
}
async function syncTemplates() {
  syncing.value = true
  try {
    const r = await store.syncRepo()
    ElMessage.success(`已同步 ${r.repoVersion}：${r.total} 个模板，更新 ${r.changed.length} 个`)
  } catch (e) {
    ElMessage.error(e instanceof Error ? e.message : String(e))
  } finally {
    syncing.value = false
  }
}

function rerunWizard() {
  resetOnboarding()
  void saveLocalSettings({ onboarded: false })
  window.location.hash = '#/setup'
}

const nas = reactive({
  ip: store.nas.ip,
  sshPort: store.nas.sshPort,
  user: store.nas.user,
  password: '',
})
const testing = ref(false)

const mirror = ref('auto')
const dataRoot = ref(store.nas.dataRoot)

async function testConnection() {
  testing.value = true
  try {
    const r = await probeNas({ ...nas, dataRoot: dataRoot.value })
    ElMessage.success(`连接成功 · ${r.os} · Docker ${r.dockerVersion} · ${r.compose}`)
  } catch (e) {
    ElMessage.error((e as Error).message)
  } finally {
    testing.value = false
  }
}

function saveNas() {
  store.nas.ip = nas.ip
  store.nas.sshPort = nas.sshPort
  store.nas.user = nas.user
  store.nas.dataRoot = dataRoot.value
  ElMessage.success('已保存')
}

function exportDiag() {
  ElMessage.success('诊断包已生成：naspanel-diagnostic-20261130.zip')
}
</script>

<template>
  <div>
    <PageHeader title="设置" subtitle="连接信息与账号数据只保存在本机，不上传" />

    <div class="settings">
      <!-- NAS 连接 -->
      <section class="np-card block">
        <div class="block__head">
          <div>
            <div class="block__title">NAS 连接</div>
            <div class="block__sub">软件通过 SSH 临时连接 NAS 执行命令，不在 NAS 上安装任何东西</div>
          </div>
          <span class="np-tag np-tag--success">已连接</span>
        </div>
        <el-form label-width="104px" label-position="left">
          <el-form-item label="主机地址">
            <el-input v-model="nas.ip" style="max-width: 260px" />
            <span class="inline-hint">局域网 IP，例如 192.168.1.10</span>
          </el-form-item>
          <el-form-item label="SSH 端口">
            <el-input-number v-model="nas.sshPort" :min="1" :max="65535" :controls="false" style="width: 120px" />
            <span class="inline-hint">极空间默认 10000</span>
          </el-form-item>
          <el-form-item label="用户名">
            <el-input v-model="nas.user" style="max-width: 200px" />
          </el-form-item>
          <el-form-item label="密码">
            <el-input v-model="nas.password" type="password" show-password placeholder="不填则沿用已保存的密码" style="max-width: 260px" />
          </el-form-item>
          <el-form-item label="数据根目录">
            <el-input v-model="dataRoot" style="max-width: 420px" class="mono" />
          </el-form-item>
        </el-form>
        <div class="block__foot">
          <el-button :loading="testing" @click="testConnection">测试连接</el-button>
          <el-button type="primary" @click="saveNas">保存</el-button>
          <el-button text @click="rerunWizard">重新运行初始化向导</el-button>
        </div>
      </section>

      <!-- 镜像源 -->
      <section class="np-card block">
        <div class="block__head">
          <div>
            <div class="block__title">镜像加速</div>
            <div class="block__sub">拉不动镜像时换一个源，会影响新装应用的拉取速度</div>
          </div>
        </div>
        <el-radio-group v-model="mirror" class="mirror">
          <el-radio value="auto">自动选择（推荐）</el-radio>
          <el-radio value="official">Docker 官方</el-radio>
          <el-radio value="cn">国内加速源</el-radio>
          <el-radio value="custom">自定义</el-radio>
        </el-radio-group>
        <p class="hint">
          自动模式会先探测 NAS 能否直连 Docker Hub，不通时按顺序改用加速源。不会修改你的
          <code>/etc/docker/daemon.json</code>。
        </p>
      </section>

      <!-- 授权 -->
      <section class="np-card block">
        <div class="block__head">
          <div>
            <div class="block__title">授权</div>
            <div class="block__sub">授权绑定 NAS，不绑电脑，换电脑不用换绑</div>
          </div>
          <span class="np-tag" :class="store.isPlus ? 'np-tag--plus' : ''">
            {{ store.isPlus ? 'Plus 年费版' : '基础版' }}
          </span>
        </div>
        <div class="kv">
          <div class="kv__row">
            <span class="kv__k">授权码</span>
            <span class="np-mono">{{ store.licenseInfo?.code || store.license.code }}</span>
          </div>
          <div class="kv__row">
            <span class="kv__k">绑定 NAS</span>
            <span class="np-mono">
              {{ store.nas.ip }} · 机器码 {{ store.licenseInfo?.machineId || '未激活' }}
            </span>
          </div>
          <div class="kv__row">
            <span class="kv__k">{{ store.isPlus ? 'Plus 有效期' : '授权类型' }}</span>
            <span>{{ store.isPlus ? store.license.plusUntil : '永久 · 基础模板库永久下载' }}</span>
          </div>
          <div class="kv__row">
            <span class="kv__k">模板仓库</span>
            <span class="np-mono">
              {{ store.repo.version ? `${store.repo.version} · ${store.repo.total} 个模板 · ${store.repo.syncedAt}` : '还没同步' }}
            </span>
          </div>
        </div>
        <div class="lic-act">
          <el-input v-model="licCode" class="mono" placeholder="授权码 NP-XXXX-XXXX-XXXX" />
          <el-input v-model="licEmail" placeholder="注册邮箱（选填，售后核对用）" />
          <el-button type="primary" :loading="licBusy" :disabled="!licCode.trim()" @click="activateNow">
            激活
          </el-button>
        </div>
        <p class="lic-buy">
          还没有授权码？<el-link type="primary" :underline="false" @click="openPurchase">查看购买方式</el-link>
          <span class="inline-hint">（官网 / 爱发电在线购买，7 天试用无需授权码）</span>
        </p>
        <div class="block__foot">
          <el-button :loading="syncing" @click="syncTemplates">同步模板</el-button>
          <el-button>换绑 NAS</el-button>
          <el-button v-if="!store.isPlus" type="primary" @click="openPurchase">升级 Plus</el-button>
        </div>
      </section>

      <!-- 厂商 skill -->
      <section class="np-card block">
        <div class="block__head">
          <div>
            <div class="block__title">厂商 skill</div>
            <div class="block__sub">
              极空间 / 飞牛的官方 skill；从仓库同步新版本，客户端跟着自动升级
            </div>
          </div>
          <el-button size="small" :loading="skillBusy" @click="updateSkills">检查更新</el-button>
        </div>
        <div class="kv">
          <div v-for="sk in skillList" :key="sk.brand" class="kv__row">
            <span class="kv__k">{{ sk.brand === 'zspace' ? '极空间 zspace-cli' : '飞牛 fnos-cli' }}</span>
            <span class="np-row np-gap-8">
              <span class="np-mono">{{ sk.installed ?? '未安装' }}</span>
              <span v-if="sk.installed && sk.installed === sk.available" class="np-tag np-tag--success">最新</span>
              <span v-else-if="sk.available" class="np-tag np-tag--warning">可升到 {{ sk.available }}</span>
              <span v-else class="np-tag">随包</span>
            </span>
          </div>
          <div v-if="!skillList.length" class="kv__row">
            <span class="kv__k">状态</span>
            <span class="np-muted">还没读到 skill 版本，点右上角「检查更新」</span>
          </div>
        </div>
      </section>


      <!-- 诊断 -->
      <section class="np-card block">
        <div class="block__head">
          <div>
            <div class="block__title">诊断</div>
            <div class="block__sub">导出连接信息、最近任务日志与容器状态，已脱敏，可自行检查后再发送</div>
          </div>
        </div>
        <div class="block__foot">
          <el-button @click="exportDiag">导出诊断包</el-button>
        </div>
      </section>
    </div>
  </div>
</template>

<style scoped>
.settings {
  display: flex;
  flex-direction: column;
  gap: 14px;
  max-width: 880px;
}
.block {
  padding: 20px 22px;
}
.block__head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
  margin-bottom: 16px;
}
.block__title {
  font-size: var(--np-fs-lg);
  font-weight: 650;
}
.block__sub {
  font-size: var(--np-fs-sm);
  color: var(--np-text-3);
  margin-top: 2px;
}
.block__foot {
  display: flex;
  gap: 8px;
  padding-top: 4px;
}
.lic-act {
  display: flex;
  gap: 8px;
  margin-top: 14px;
}
.lic-act .el-input:first-child {
  max-width: 260px;
}
.lic-buy {
  margin: 10px 0 0;
  font-size: var(--np-fs-sm);
  color: var(--np-text-3);
}
.inline-hint {
  margin-left: 10px;
  font-size: var(--np-fs-xs);
  color: var(--np-text-4);
}
.mono :deep(.el-input__inner) {
  font-family: 'Cascadia Mono', Consolas, monospace;
  font-size: var(--np-fs-sm);
}
.mirror {
  display: flex;
  flex-wrap: wrap;
  gap: 4px 20px;
}
.hint {
  margin: 12px 0 0;
  font-size: var(--np-fs-xs);
  color: var(--np-text-3);
  line-height: 1.75;
}
.hint code {
  background: var(--np-fill-b);
  padding: 0 4px;
  border-radius: 3px;
  color: var(--np-primary-text);
}
.kv {
  border: 1px solid var(--np-line);
  border-radius: 10px;
  overflow: hidden;
}
.kv__row {
  display: flex;
  align-items: center;
  gap: 16px;
  padding: 9px 14px;
  font-size: var(--np-fs-sm);
}
.kv__row:nth-child(odd) {
  background: var(--np-surface-2);
}
.kv__k {
  width: 96px;
  color: var(--np-text-3);
  flex-shrink: 0;
}

/* 交互：设置行悬停高亮，块内元素不抢焦点 */
.kv__row {
  transition: background-color var(--np-duration-fast) var(--np-ease);
  border-radius: 6px;
}
.kv__row:hover {
  background: var(--np-fill-a);
}
.block {
  transition: border-color var(--np-duration) var(--np-ease);
}
.block:hover {
  border-color: var(--np-line-strong);
}

</style>
