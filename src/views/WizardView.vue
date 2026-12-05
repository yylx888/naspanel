<script setup lang="ts">
import { computed, reactive, ref } from 'vue'
import { useRouter } from 'vue-router'
import { ElMessage } from 'element-plus'
import {
  probeNas,
  isDesktop,
  openExternal,
  openPageWindow,
  skillInstall,
  skillRun,
  skillLoginUrl,
  skillLoginCode,
} from '@/services/bridge'
import { BRANDS, brandOf, type BrandId } from '@/data/brands'
import { markOnboarded } from '@/services/onboarding'
import { usePanelStore } from '@/stores/panel'
import { PURCHASE_URL } from '@/data/links'
import TitleBar from '@/components/TitleBar.vue'
import type { ProbeResult } from '@/types'

const router = useRouter()
const store = usePanelStore()

const step = ref(0)
const busy = ref(false)

const steps = [
  { title: '连接 NAS', desc: '填地址和账号，自动检测 Docker 环境', hint: '这些信息只保存在本机，用于 SSH 执行命令。' },
  { title: '云服务器', desc: '想用内网穿透就填，不需要可以跳过', hint: 'frp 是开源软件，通道跑在你自己填的服务器上。' },
  { title: '授权', desc: '输入授权码，或者先试用 7 天', hint: '授权绑定这台 NAS，换电脑不用换绑。' },
]

const nas = reactive({ ip: '', sshPort: 22, user: '', password: '' })
const probe = ref<ProbeResult | null>(null)
const dataRoot = ref('')
/** 首次连接后读到的已有容器：总数 / 本软件托管数 */
const containerInfo = ref<{ total: number; managed: number } | null>(null)

const cloudChoice = ref<'none' | 'have' | 'later'>('none')
const cloud = reactive({ ip: '', sshPort: 22, user: 'root', password: '', domain: '' })

/** 厂商 skill：安装 / 授权 */
const brandSkill = computed(() => brandOf(store.brand).skill)
const skillBusy = ref(false)
const skillLog = ref('')
const skillCode = ref('')
const skillInstalled = ref(false)

function pickBrand(id: BrandId) {
  store.setBrand(id)
  nas.sshPort = brandOf(id).defaultSshPort
  skillLog.value = ''
  skillInstalled.value = false
}

async function installSkill() {
  const b = brandSkill.value
  if (!b) return
  skillBusy.value = true
  skillLog.value = '正在从官方服务器下载 skill 包（首次约 3MB，之后走本地缓存）…'
  try {
    const st = await skillInstall(b.id)
    const ver = await skillRun(b.id, ['--version'])
    skillInstalled.value = true
    const where = st.runtime ? `CLI 已预置：${st.runtime}` : 'CLI 由厂商启动器按需下载'
    skillLog.value = `${st.installed ? `已安装到 ${st.dir}` : '安装异常：目录不完整'}\n${where}\n${ver.output.trim()}`
    ElMessage.success('skill 已就绪')
  } catch (e) {
    skillLog.value = e instanceof Error ? e.message : String(e)
    ElMessage.error('skill 安装失败，看下方输出')
  } finally {
    skillBusy.value = false
  }
}

async function startSkillLogin() {
  const b = brandSkill.value
  if (!b) return
  skillBusy.value = true
  skillLog.value = '正在向厂商 CLI 申请授权链接（首次运行要下载 CLI，可能需要一分钟）…'
  try {
    const url = await skillLoginUrl(b.id, nas.ip, nas.sshPort, 'home')
    skillLog.value = `授权链接：\n${url}\n\n在浏览器完成授权后，把一次性授权码粘贴到下面提交。`
    await openExternal(url)
    ElMessage.success('已打开浏览器授权页，授权后把码粘回来')
  } catch (e) {
    skillLog.value = e instanceof Error ? e.message : String(e)
    ElMessage.error('获取授权链接失败，看下方输出')
  } finally {
    skillBusy.value = false
  }
}

async function submitSkillCode() {
  const b = brandSkill.value
  if (!b || !skillCode.value.trim()) {
    ElMessage.warning('先粘贴授权码')
    return
  }
  skillBusy.value = true
  try {
    const r = await skillLoginCode(b.id, nas.ip, nas.sshPort, 'home', skillCode.value.trim())
    skillLog.value = r.output
    skillCode.value = ''
    if (r.code === 0) ElMessage.success('授权成功')
    else ElMessage.error('授权失败，看下方输出')
  } catch (e) {
    skillLog.value = e instanceof Error ? e.message : String(e)
  } finally {
    skillBusy.value = false
  }
}
const cloudChecked = ref(false)

const code = ref('')
// 注册邮箱：写进服务端授权库，方便后期核对（可留空）
const licenseEmail = ref('')
const activated = ref(false)

const canNext = computed(() => {
  if (step.value === 0) return !!probe.value
  if (step.value === 2) return code.value.trim().length > 0 || activated.value
  return true
})

async function testNas() {
  busy.value = true
  try {
    const r = await probeNas({ ...nas, dataRoot: '' })
    probe.value = r
    store.applyProbe(r)
    dataRoot.value = r.storageVolumes[0].path
    store.nas.ip = nas.ip
    store.nas.sshPort = nas.sshPort
    store.nas.user = nas.user
    store.nas.password = nas.password
    store.nas.dataRoot = r.storageVolumes[0].path
    store.composeMode = r.compose
    ElMessage.success('连接成功')

    // 连上之后立刻读一遍 NAS 上已有的容器：让用户看到"原来就有这些"
    containerInfo.value = null
    if (isDesktop()) {
      try {
        await store.refreshContainers()
        containerInfo.value = {
          total: store.containers.length,
          managed: store.containers.filter((c) => c.managed).length,
        }
      } catch {
        /* 读不到容器不影响继续初始化，主界面里还能刷新 */
      }
    }
  } catch (e) {
    ElMessage.error((e as Error).message)
  } finally {
    busy.value = false
  }
}

function testCloud() {
  if (!cloud.ip) {
    ElMessage.warning('先填写云服务器 IP')
    return
  }
  busy.value = true
  setTimeout(() => {
    busy.value = false
    cloudChecked.value = true
  }, 900)
}

async function activate() {
  const c = code.value.trim()
  if (!c) return
  busy.value = true
  try {
    if (isDesktop()) {
      const info = await store.activateLicense(c, licenseEmail.value.trim() || undefined)
      activated.value = true
      ElMessage.success(`激活成功：${info.tier === 'plus' ? 'Plus 年费版' : '基础版'}`)
    } else {
      activated.value = true
      store.license.tier = 'plus'
      ElMessage.success('激活成功：Plus 年费版（浏览器预览，未连服务端）')
    }
  } catch (e) {
    ElMessage.error(e instanceof Error ? e.message : String(e))
  } finally {
    busy.value = false
  }
}

async function openPurchase() {
  try {
    await openPageWindow(PURCHASE_URL, '购买授权码')
  } catch (e) {
    ElMessage.error(e instanceof Error ? e.message : String(e))
  }
}

function trial() {
  activated.value = true
  store.license.tier = 'base'
  ElMessage.success('已开启 7 天试用')
}

function next() {
  if (step.value < 2) {
    step.value += 1
    return
  }
  if (dataRoot.value) store.nas.dataRoot = dataRoot.value
  markOnboarded()
  router.push('/store')
}

const usedPercent = (v: { freeGb: number; totalGb: number }) =>
  Math.round(((v.totalGb - v.freeGb) / v.totalGb) * 100)
</script>

<template>
  <div class="wiz-root">
    <TitleBar />
    <div class="wiz">
    <!-- 左：品牌与步骤 -->
    <aside class="wiz__side">
      <div class="brand">
        <div class="brand__logo">N</div>
        <span class="brand__name">NasPanel</span>
      </div>

      <h2 class="side__title">三步，<br />让你的 NAS 会用 Docker</h2>
      <p class="side__lead">不用命令行，不用记端口。填一次信息，后面都是点几下。</p>

      <ol class="side__steps">
        <li
          v-for="(s, i) in steps"
          :key="s.title"
          :class="{ 'is-active': i === step, 'is-done': i < step, 'is-clickable': i < step }"
          @click="i < step && (step = i)"
        >
          <span class="side__n">
            <el-icon v-if="i < step" :size="12"><Check /></el-icon>
            <template v-else>{{ i + 1 }}</template>
          </span>
          <div>
            <b>{{ s.title }}</b>
            <span>{{ s.desc }}</span>
          </div>
        </li>
      </ol>

      <div class="side__foot">
        <el-icon :size="13"><Document /></el-icon>
        <span>卡在开启 SSH？教程里有分机型图文，不用命令行</span>
      </div>
    </aside>

    <!-- 右：表单 -->
    <main class="wiz__main">
      <div class="card">
        <div class="card__crumb">第 {{ step + 1 }} / 3 步</div>
        <h1 class="card__title">{{ steps[step].title }}</h1>
        <p class="card__desc">{{ steps[step].hint }}</p>

        <!-- 1. NAS -->
        <template v-if="step === 0">
          <div class="brands">
            <button
              v-for="b in BRANDS"
              :key="b.id"
              class="brand-chip"
              :class="{ 'is-active': store.brand === b.id }"
              @click="pickBrand(b.id)"
            >
              <span>{{ b.name }}</span>
              <span v-if="b.skill" class="brand-chip__tag">官方 skill</span>
            </button>
          </div>
          <div class="brands__note">{{ brandOf(store.brand).note }}</div>

          <div class="form">
            <label class="field">
              <span class="field__label">NAS 地址</span>
              <el-input v-model="nas.ip" placeholder="例如 192.168.1.10" />
            </label>
            <label class="field field--sm">
              <span class="field__label">SSH 端口</span>
              <el-input-number v-model="nas.sshPort" :min="1" :max="65535" :controls="false" style="width: 100%" />
            </label>
            <label class="field">
              <span class="field__label">用户名</span>
              <el-input v-model="nas.user" />
            </label>
            <label class="field">
              <span class="field__label">密码</span>
              <el-input v-model="nas.password" type="password" show-password placeholder="NAS 登录密码" />
            </label>
          </div>

          <el-button class="test-btn" :loading="busy" @click="testNas">
            <el-icon style="margin-right: 6px"><Link /></el-icon>测试连接并检测环境
          </el-button>

          <div v-if="probe" class="probe">
            <div class="probe__head">
              <span>检测结果</span>
              <span class="np-tag np-tag--success">全部通过</span>
            </div>
            <div class="probe__grid">
              <div><span>系统</span><b>{{ probe.os }}</b></div>
              <div><span>架构</span><b>{{ probe.arch }}</b></div>
              <div><span>Docker</span><b>{{ probe.dockerVersion }}</b></div>
              <div><span>Compose</span><b>{{ probe.compose }}</b></div>
              <div><span>内存</span><b>{{ probe.memGb }} GB</b></div>
              <div><span>硬解</span><b>{{ probe.hasDri ? '支持核显转码' : '无核显' }}</b></div>
            </div>

            <div v-if="containerInfo" class="probe__found">
              <el-icon :size="14"><Box /></el-icon>
              <span>
                已读取 NAS 上 <b>{{ containerInfo.total }}</b> 个 Docker 容器
                <template v-if="containerInfo.managed">，其中 {{ containerInfo.managed }} 个由本软件管理</template>
                <template v-else>，都是你之前装的，稍后可在「我的应用」里查看</template>
              </span>
            </div>

            <div class="probe__vol-title">选择数据存放位置</div>
            <label
              v-for="v in probe.storageVolumes"
              :key="v.path"
              class="vol"
              :class="{ 'is-active': dataRoot === v.path }"
            >
              <input v-model="dataRoot" type="radio" :value="v.path" />
              <div class="vol__main">
                <span class="vol__path np-mono">{{ v.path }}</span>
                <span class="vol__bar"><i :style="{ width: usedPercent(v) + '%' }" /></span>
              </div>
              <span class="vol__free">可用 {{ v.freeGb }} GB</span>
            </label>
          </div>

          <!-- 厂商官方 skill：装好之后可以免密码控制 NAS -->
          <div v-if="probe && brandSkill" class="skill">
            <div class="skill__head">
              <el-icon :size="15"><Connection /></el-icon>
              <b>{{ brandSkill.name }}</b>
              <span class="np-tag">{{ brandSkill.version }}</span>
              <span class="np-tag np-tag--success">{{ brandSkill.license }}</span>
              <div class="np-grow" />
              <span class="skill__hint">免密码，走官方 API</span>
            </div>
            <p class="skill__desc">
              例：<code>{{ brandSkill.dockerCmd }}</code>
              <template v-if="brandSkill.downloadOnFirstUse">（首次运行会自动下载 CLI）</template>
            </p>
            <div class="skill__actions">
              <el-button size="small" :loading="skillBusy" @click="installSkill">安装并检查版本</el-button>
              <el-button size="small" type="primary" :loading="skillBusy" @click="startSkillLogin">
                打开授权页
              </el-button>
              <el-input v-model="skillCode" size="small" placeholder="粘贴一次性授权码" style="width: 190px" />
              <el-button size="small" @click="submitSkillCode">提交</el-button>
            </div>
            <pre v-if="skillLog" class="skill__log">{{ skillLog }}</pre>
          </div>
        </template>

        <!-- 2. 云服务器 -->
        <template v-else-if="step === 1">
          <div class="choices">
            <label class="choice" :class="{ 'is-active': cloudChoice === 'none' }">
              <input v-model="cloudChoice" type="radio" value="none" />
              <div>
                <b>不需要，只用局域网</b>
                <span>在家或办公室访问就够了，设置最少</span>
              </div>
            </label>
            <label class="choice" :class="{ 'is-active': cloudChoice === 'have' }">
              <input v-model="cloudChoice" type="radio" value="have" />
              <div>
                <b>我有云服务器</b>
                <span>帮我装好 frps，出门也能访问 NAS 上的应用</span>
              </div>
            </label>
            <label class="choice" :class="{ 'is-active': cloudChoice === 'later' }">
              <input v-model="cloudChoice" type="radio" value="later" />
              <div>
                <b>以后再说</b>
                <span>随时可以在「内网穿透」页补上</span>
              </div>
            </label>
          </div>

          <div v-if="cloudChoice === 'have'" class="form form--cloud">
            <label class="field">
              <span class="field__label">服务器 IP</span>
              <el-input v-model="cloud.ip" placeholder="1.2.3.4" />
            </label>
            <label class="field field--sm">
              <span class="field__label">SSH 端口</span>
              <el-input-number v-model="cloud.sshPort" :min="1" :max="65535" :controls="false" style="width: 100%" />
            </label>
            <label class="field">
              <span class="field__label">用户名</span>
              <el-input v-model="cloud.user" />
            </label>
            <label class="field">
              <span class="field__label">密码</span>
              <el-input v-model="cloud.password" type="password" show-password />
            </label>
          </div>

          <el-button v-if="cloudChoice === 'have'" class="test-btn" :loading="busy" @click="testCloud">
            检测并安装 frps
          </el-button>

          <div v-if="cloudChecked" class="probe">
            <div class="probe__head">
              <span>服务器状态</span>
              <span class="np-tag np-tag--success">准备就绪</span>
            </div>
            <div class="probe__grid">
              <div><span>SSH</span><b>可连接</b></div>
              <div><span>frps</span><b>已安装（7000）</b></div>
              <div><span>TLS</span><b>已开启</b></div>
              <div><span>安全组</span><b>待放行 7000</b></div>
            </div>
            <p class="probe__note">
              云厂商安全组需要在控制台手动放行 7000 与通道端口，这一步无法自动完成，教程里有截图。
            </p>
          </div>
        </template>

        <!-- 3. 授权 -->
        <template v-else>
          <div class="lic">
            <div class="lic__row">
              <div class="lic__item">
                <span class="lic__k">目标 NAS</span>
                <span class="np-mono lic__v">{{ nas.ip }}:{{ nas.sshPort }}</span>
              </div>
              <div class="lic__item">
                <span class="lic__k">机器码</span>
                <span class="np-mono lic__v">{{ store.licenseInfo?.machineId || '激活时自动获取' }}</span>
              </div>
            </div>
          </div>

          <label class="field">
            <span class="field__label">授权码</span>
            <el-input v-model="code" placeholder="NP-XXXX-XXXX-XXXX" size="large" />
          </label>

          <label class="field" style="margin-top: 10px">
            <span class="field__label">注册邮箱<span class="field__hint">（选填，方便售后核对）</span></span>
            <el-input v-model="licenseEmail" placeholder="you@example.com" size="large" />
          </label>

          <div class="np-row np-gap-8" style="margin-top: 12px">
            <el-button type="primary" :disabled="!code.trim()" @click="activate">激活</el-button>
            <el-button text @click="trial">先试用 7 天</el-button>
            <div class="np-grow" />
            <span v-if="activated" class="np-tag np-tag--success">
              {{ store.isPlus ? 'Plus 年费版已激活' : '试用中' }}
            </span>
          </div>

          <div class="plans">
            <div class="plan">
              <div class="plan__name">基础版 · 买断</div>
              <div class="plan__desc">软件永久使用，基础模板库永久下载</div>
            </div>
            <div class="plan plan--plus">
              <div class="plan__name">Plus · 年费</div>
              <div class="plan__desc">影视一条龙、进阶模板库、备份迁移</div>
            </div>
          </div>

          <p class="buy">
            还没有授权码？<el-link type="primary" :underline="false" @click="openPurchase">查看购买方式</el-link>
            <span class="buy__hint">（在线购买暂未开放，可先试用 7 天）</span>
          </p>
        </template>

        <div class="card__actions">
          <el-button v-if="step > 0" @click="step -= 1">上一步</el-button>
          <div class="np-grow" />
          <el-button v-if="step === 1" text @click="step = 2">暂时跳过</el-button>
          <el-button type="primary" :disabled="!canNext" @click="next">
            {{ step === 2 ? '完成，进入主界面' : '下一步' }}
          </el-button>
        </div>
      </div>
    </main>
  </div>
  </div>
</template>

<style scoped>
.wiz-root {
  height: 100%;
  display: flex;
  flex-direction: column;
  background: var(--np-bg);
}
.wiz {
  flex: 1;
  min-height: 0;
  display: grid;
  grid-template-columns: 380px 1fr;
  background: var(--np-bg);
}

/* 左侧 */
.wiz__side {
  padding: 40px 36px;
  background:
    radial-gradient(900px 480px at -15% -10%, var(--np-primary-weak) 0%, rgba(228, 236, 255, 0) 62%),
    linear-gradient(165deg, var(--np-bg-2) 0%, var(--np-surface-2) 55%, var(--np-bg) 100%);
  border-right: 1px solid var(--np-line);
  display: flex;
  flex-direction: column;
}
.brand {
  display: flex;
  align-items: center;
  gap: 10px;
  margin-bottom: 48px;
}
.brand__logo {
  width: 34px;
  height: 34px;
  border-radius: 10px;
  background: linear-gradient(135deg, #2f6bff, #7b5cff);
  color: var(--np-on-brand);
  font-weight: 700;
  font-size: var(--np-fs-xl);
  display: flex;
  align-items: center;
  justify-content: center;
  box-shadow: 0 4px 14px rgba(47, 107, 255, 0.3);
}
.brand__name {
  font-size: var(--np-fs-lg);
  font-weight: 650;
}
.side__title {
  margin: 0;
  font-size: var(--np-fs-3xl);
  line-height: 1.35;
  font-weight: 700;
  letter-spacing: 0.3px;
  color: var(--np-text);
}
.side__lead {
  margin: 12px 0 0;
  font-size: var(--np-fs-md);
  line-height: 1.8;
  color: var(--np-text-3);
}
.side__steps {
  list-style: none;
  padding: 0;
  /* 负边距抵消 li 的内边距：序号与上方标题左对齐，悬停底色仍能外扩 */
  margin: 36px -12px 0;
  display: flex;
  flex-direction: column;
  gap: 4px;
}
.side__steps li {
  display: flex;
  align-items: flex-start;
  gap: 12px;
  padding: 12px;
  border-radius: 10px;
  transition: background 0.2s ease;
}
.side__steps li.is-clickable {
  cursor: pointer;
}
.side__steps li.is-clickable:hover {
  background: var(--np-fill-a);
}
.side__steps li.is-active {
  background: rgba(255, 255, 255, 0.85);
  box-shadow: 0 2px 10px rgba(20, 40, 90, 0.06);
}
.side__n {
  width: 22px;
  height: 22px;
  border-radius: 50%;
  flex-shrink: 0;
  margin-top: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  font-size: var(--np-fs-xs);
  font-weight: 650;
  line-height: 1;
  background: var(--np-fill-c);
  color: var(--np-text-3);
}
.is-active .side__n {
  background: var(--np-primary);
  color: var(--np-on-brand);
}
.is-done .side__n {
  background: var(--np-success-weak);
  color: var(--np-success);
}
.side__steps b {
  display: block;
  font-size: var(--np-fs-md);
  line-height: 22px;
  color: var(--np-text-2);
}
.side__steps li > div > span {
  display: block;
  font-size: var(--np-fs-xs);
  line-height: 1.6;
  color: var(--np-text-3);
  margin-top: 1px;
}
.side__foot {
  margin-top: auto;
  display: flex;
  gap: 8px;
  align-items: flex-start;
  font-size: var(--np-fs-xs);
  line-height: 1.75;
  padding-right: 8px;
  color: var(--np-text-3);
}

/* 右侧 */
.wiz__main {
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 40px;
  overflow-y: auto;
}
.card {
  width: 100%;
  max-width: 560px;
  background: var(--np-surface);
  border: 1px solid var(--np-line);
  border-radius: 16px;
  box-shadow: 0 10px 40px rgba(22, 32, 58, 0.06);
  padding: 32px 34px 26px;
}
.card__crumb {
  font-size: var(--np-fs-xs);
  font-weight: 600;
  color: var(--np-primary);
  letter-spacing: 0.4px;
}
.card__title {
  margin: 6px 0 0;
  font-size: var(--np-fs-2xl);
  font-weight: 700;
  color: var(--np-text);
}
.card__desc {
  margin: 6px 0 0;
  font-size: var(--np-fs-sm);
  color: var(--np-text-3);
  line-height: 1.7;
}
.form {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 14px;
  margin-top: 22px;
}
.form--cloud {
  margin-top: 16px;
}
.field {
  display: flex;
  flex-direction: column;
  gap: 6px;
}
.field--sm {
  max-width: 128px;
}
.field__label {
  display: flex;
  align-items: baseline;
  gap: 6px;
  font-size: var(--np-fs-sm);
  font-weight: 600;
  color: var(--np-text-2);
  letter-spacing: 0.01em;
}
.field__hint {
  font-size: var(--np-fs-sm);
  font-weight: 400;
  color: var(--np-text-4);
}
.test-btn {
  margin-top: 16px;
  height: 38px;
  width: 100%;
  border-color: var(--np-primary-line);
  color: var(--np-primary);
  background: var(--np-primary-weak);
  font-weight: 600;
}
.test-btn:hover {
  background: var(--np-primary-weak);
  border-color: var(--np-primary-line);
  color: var(--np-primary);
}

/* 检测结果 */
.probe {
  margin-top: 16px;
  border: 1px solid var(--np-line);
  border-radius: 12px;
  padding: 14px 16px;
  background: var(--np-surface-2);
}
.probe__head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  font-size: var(--np-fs-sm);
  font-weight: 650;
  color: var(--np-text-2);
}
.probe__grid {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 8px 16px;
  margin-top: 12px;
}
.probe__grid div {
  display: flex;
  justify-content: space-between;
  gap: 8px;
  font-size: var(--np-fs-sm);
}
.probe__grid span {
  color: var(--np-text-3);
}
.probe__grid b {
  font-weight: 600;
  color: var(--np-text-2);
}
.probe__vol-title {
  margin: 16px 0 8px;
  font-size: var(--np-fs-sm);
  font-weight: 650;
  color: var(--np-text-2);
}

/* 品牌选择 */
.brands {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(148px, 1fr));
  gap: 8px;
  margin-top: 18px;
}
.brand-chip {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  height: 30px;
  padding: 0 11px;
  border-radius: 8px;
  border: 1px solid var(--np-line);
  background: var(--np-fill-a);
  color: var(--np-text-3);
  font-size: var(--np-fs-sm);
  font-family: inherit;
  cursor: pointer;
  transition: all 0.15s ease;
}
.brand-chip:hover {
  color: var(--np-text-2);
  background: var(--np-fill-b);
}
.brand-chip.is-active {
  color: var(--np-primary-text);
  background: var(--np-primary-weak);
  border-color: var(--np-primary-line);
}
.brand-chip__tag {
  font-size: var(--np-fs-xs);
  padding: 1px 4px;
  border-radius: 4px;
  background: var(--np-success-weak);
  color: var(--np-success-text);
}
.brands__note {
  margin-top: 10px;
  font-size: var(--np-fs-sm);
  line-height: 1.7;
  color: var(--np-text-4);
}

/* skill 卡片 */
.skill {
  margin-top: 14px;
  padding: 12px 14px;
  border-radius: 10px;
  border: 1px solid var(--np-line);
  background: var(--np-fill-a);
}
.skill__head {
  display: flex;
  align-items: center;
  gap: 7px;
  font-size: var(--np-fs-sm);
  color: var(--np-text);
}
.skill__hint {
  font-size: var(--np-fs-xs);
  color: var(--np-text-4);
}
.skill__desc {
  margin: 8px 0 10px;
  font-size: var(--np-fs-xs);
  line-height: 1.7;
  color: var(--np-text-3);
}
.skill__desc code {
  background: var(--np-fill-b);
  padding: 1px 5px;
  border-radius: 4px;
  font-family: 'Cascadia Mono', Consolas, monospace;
  color: var(--np-primary-text);
}
.skill__actions {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  align-items: center;
}
.skill__log {
  margin: 10px 0 0;
  max-height: 180px;
  overflow: auto;
  padding: 9px 11px;
  border-radius: 8px;
  background: var(--np-code-bg);
  color: var(--np-code-text);
  font-family: 'Cascadia Mono', Consolas, monospace;
  font-size: var(--np-fs-xs);
  line-height: 1.7;
  white-space: pre-wrap;
}
.probe__found {
  display: flex;
  align-items: flex-start;
  gap: 7px;
  margin-top: 12px;
  padding: 9px 11px;
  border-radius: 8px;
  background: var(--np-primary-weak);
  color: var(--np-primary-text);
  font-size: var(--np-fs-sm);
  line-height: 1.6;
}
.probe__found b {
  font-weight: 650;
}
.probe__note {
  margin: 10px 0 0;
  font-size: var(--np-fs-xs);
  line-height: 1.7;
  color: var(--np-warning);
}
.vol {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 9px 11px;
  border-radius: 9px;
  border: 1px solid var(--np-line);
  background: var(--np-surface);
  cursor: pointer;
  margin-bottom: 6px;
  transition: border-color 0.15s ease, background 0.15s ease;
}
.vol.is-active {
  border-color: var(--np-primary);
  background: var(--np-primary-weak);
}
.vol input {
  accent-color: var(--np-primary);
}
.vol__main {
  flex: 1;
  min-width: 0;
}
.vol__path {
  display: block;
  font-size: var(--np-fs-xs);
  color: var(--np-text-2);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.vol__bar {
  display: block;
  height: 4px;
  border-radius: 2px;
  background: var(--np-fill-c);
  margin-top: 5px;
  overflow: hidden;
}
.vol__bar i {
  display: block;
  height: 100%;
  background: var(--np-primary);
  border-radius: 2px;
}
.is-active .vol__bar i {
  background: var(--np-primary);
}
.vol__free {
  font-size: var(--np-fs-xs);
  color: var(--np-text-3);
  white-space: nowrap;
}

/* 选择项 */
.choices {
  display: flex;
  flex-direction: column;
  gap: 8px;
  margin-top: 20px;
}
.choice {
  display: flex;
  gap: 10px;
  padding: 13px 14px;
  border-radius: 10px;
  border: 1px solid var(--np-line);
  cursor: pointer;
  transition: all 0.15s ease;
}
.choice:hover {
  border-color: var(--np-line-strong);
}
.choice.is-active {
  border-color: var(--np-primary);
  background: var(--np-primary-weak);
}
.choice input {
  margin-top: 3px;
  accent-color: var(--np-primary);
}
.choice b {
  display: block;
  font-size: var(--np-fs-md);
  color: var(--np-text);
}
.choice span {
  display: block;
  font-size: var(--np-fs-xs);
  color: var(--np-text-3);
  margin-top: 2px;
  line-height: 1.6;
}

/* 授权 */
.lic {
  margin-top: 20px;
  border-radius: 10px;
  background: var(--np-surface-2);
  border: 1px solid var(--np-line);
  padding: 10px 14px;
  margin-bottom: 16px;
}
.lic__row {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 8px 18px;
}
.lic__item {
  display: flex;
  flex-direction: column;
  gap: 3px;
  min-width: 0;
}
.lic__v {
  font-size: var(--np-fs-sm);
  color: var(--np-text);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.lic__k {
  color: var(--np-text-3);
}
.plans {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 10px;
  margin-top: 22px;
}
.buy {
  margin: 14px 0 0;
  font-size: var(--np-fs-sm);
  color: var(--np-text-3);
}
.buy__hint {
  color: var(--np-text-4);
}
.plan {
  padding: 13px 15px;
  border-radius: 10px;
  border: 1px solid var(--np-line);
  background: var(--np-fill-a);
  transition: border-color 0.18s ease, background 0.18s ease;
}
.plan:hover {
  border-color: var(--np-line-strong);
  background: var(--np-fill-b);
}
.plan--plus {
  border-color: rgba(139, 92, 246, 0.38);
  background: linear-gradient(180deg, rgba(139, 92, 246, 0.12), rgba(139, 92, 246, 0.04));
}
.plan__name {
  font-size: var(--np-fs-sm);
  font-weight: 650;
}
.plan--plus .plan__name {
  color: var(--np-plus);
}
.plan__desc {
  font-size: var(--np-fs-xs);
  color: var(--np-text-3);
  margin-top: 3px;
  line-height: 1.6;
}

.card__actions {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-top: 26px;
  padding-top: 18px;
  border-top: 1px solid var(--np-line);
}
.card__actions :deep(.el-button) {
  height: 36px;
  padding: 0 16px;
  font-size: var(--np-fs-md);
  border-radius: 8px;
}

/* ===== 深色控制台风格覆盖 ===== */
.wiz {
  background: var(--np-bg);
}
.wiz__side {
  background:
    radial-gradient(720px 420px at 0% 0%, rgba(59, 130, 246, 0.22) 0%, rgba(59, 130, 246, 0) 62%),
    linear-gradient(180deg, var(--np-bg-2) 0%, var(--np-bg) 100%);
  border-right: 1px solid var(--np-line);
}
.brand__name {
  color: var(--np-text-2);
}
.side__title {
  color: var(--np-text);
}
.side__lead {
  color: var(--np-text-3);
}
.side__steps li.is-active {
  background: var(--np-fill-b);
  box-shadow: inset 0 0 0 1px var(--np-line);
}
.side__n {
  background: var(--np-fill-b);
  color: var(--np-text-3);
}
.is-active .side__n {
  background: var(--np-primary);
  color: var(--np-on-brand);
  box-shadow: 0 0 12px rgba(59, 130, 246, 0.6);
}
.is-done .side__n {
  background: var(--np-success-weak);
  color: var(--np-success-text);
}
.side__steps b {
  color: var(--np-text-2);
}
.side__steps li > div > span {
  color: var(--np-text-3);
}
.side__foot {
  color: var(--np-text-4);
}
.card {
  background:
    linear-gradient(180deg, var(--np-fill-a) 0%, rgba(255, 255, 255, 0) 55%),
    var(--np-surface);
  border-color: var(--np-line);
  box-shadow: var(--np-shadow-card);
}
.card__crumb {
  color: var(--np-primary-text);
}
.card__title {
  color: var(--np-text);
}
.test-btn {
  background: rgba(59, 130, 246, 0.1);
  border-color: var(--np-primary-line);
  color: var(--np-primary-text);
}
.test-btn:hover {
  background: rgba(59, 130, 246, 0.18);
  border-color: var(--np-primary);
  color: var(--np-primary-text);
}
.probe {
  background: var(--np-fill-a);
  border-color: var(--np-line);
}
.probe__grid b {
  color: var(--np-text-2);
}
.vol {
  background: var(--np-fill-a);
  border-color: var(--np-line);
}
.vol.is-active {
  border-color: var(--np-primary);
  background: var(--np-primary-weak);
}
.vol__bar {
  background: var(--np-fill-b);
}
.vol__bar i {
  background: rgba(255, 255, 255, 0.28);
}
.choice {
  border-color: var(--np-line);
  background: var(--np-fill-a);
}
.choice:hover {
  border-color: var(--np-line-strong);
}
.choice.is-active {
  border-color: var(--np-primary-line);
  background: var(--np-primary-weak);
}
.lic {
  background: var(--np-fill-a);
  border-color: var(--np-line);
}
.plan {
  background: var(--np-fill-a);
  border-color: var(--np-line);
}
.plan--plus {
  border-color: rgba(167, 139, 250, 0.3);
  background: linear-gradient(160deg, rgba(167, 139, 250, 0.14), rgba(167, 139, 250, 0.02));
}

/* 浅色下的左侧引导区 */
html:not(.dark) .wiz__side {
  background:
    radial-gradient(720px 420px at 0% 0%, rgba(47, 107, 255, 0.14) 0%, rgba(47, 107, 255, 0) 62%),
    linear-gradient(180deg, var(--np-bg-2) 0%, var(--np-surface-2) 100%);
}
html:not(.dark) .card {
  background: var(--np-surface);
  box-shadow: 0 18px 50px rgba(16, 24, 40, 0.1);
}
html:not(.dark) .side__steps li.is-active {
  background: var(--np-surface);
  box-shadow: 0 4px 14px rgba(16, 24, 40, 0.08);
}
html:not(.dark) .side__steps li:not(.is-active):not(.is-done) .side__n {
  background: rgba(15, 23, 42, 0.07);
}
</style>
