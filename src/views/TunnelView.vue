<script setup lang="ts">
import { computed, onMounted, reactive, ref } from 'vue'
import { ElMessage } from 'element-plus'
import { Refresh } from '@element-plus/icons-vue'
import PageHeader from '@/components/PageHeader.vue'
import DocPanel from '@/components/DocPanel.vue'
import { usePanelStore } from '@/stores/panel'
import { frpsInstallScript, tunnelApply, tunnelRemove, tunnelStatus } from '@/services/bridge'

const store = usePanelStore()

const dialog = ref(false)
const helpOpen = ref(false)
const form = reactive({
  appKey: '',
  mode: 'tcp' as 'tcp' | 'http',
  remotePort: 12083,
  subdomain: '',
})

const frpsOnline = computed(() => store.tunnelOnline)
const serverIp = computed(() => store.tunnel.serverAddr || '未填写')
const frpsPort = computed(() => store.tunnel.serverPort)

const deploying = ref(false)
const tunnelState = ref('')

/** 把界面上的通道拼成 frpc 规格并部署到 NAS */
async function deployTunnel() {
  if (!store.channels.length) {
    ElMessage.warning('先创建至少一个通道')
    return
  }
  if (!store.tunnel.serverAddr.trim()) {
    ElMessage.warning('先填 frps 服务器地址')
    return
  }
  deploying.value = true
  try {
    const spec = {
      serverAddr: store.tunnel.serverAddr.trim(),
      serverPort: store.tunnel.serverPort,
      token: store.tunnel.token,
      dataDir: `${store.nas.dataRoot.replace(/\/+$/, '')}/frpc`,
      channels: store.channels.map((c) => ({
        name: `${c.appName}-${c.localPort}`,
        mode: c.mode,
        localPort: c.localPort,
        remotePort: c.mode === 'tcp' ? c.remotePort : undefined,
        customDomain: c.mode === 'http' ? c.domain : undefined,
      })),
    }
    const r = await tunnelApply(store.nas, spec)
    tunnelState.value = r.output.trim().split('\n').slice(-8).join('\n')
    ElMessage.success('frpc 已在 NAS 上运行')
  } catch (e) {
    ElMessage.error(e instanceof Error ? e.message : String(e))
  } finally {
    deploying.value = false
  }
}

onMounted(() => {
  // 连上 NAS 就实测一次，避免用上次/默认状态冒充“已连接”
  if (store.nas.ip && store.connected) void refreshTunnel()
})

async function refreshTunnel() {
  try {
    tunnelState.value = await tunnelStatus(store.nas)
    store.tunnelOnline = tunnelState.value.includes('running')
  } catch (e) {
    ElMessage.error(e instanceof Error ? e.message : String(e))
  }
}

async function stopTunnel() {
  try {
    await tunnelRemove(store.nas)
    tunnelState.value = 'removed'
    ElMessage.success('已停止 frpc')
  } catch (e) {
    ElMessage.error(e instanceof Error ? e.message : String(e))
  }
}

/** frps 装在用户自己的服务器上，这里只给脚本文本 */
async function copyFrpsScript() {
  try {
    if (!store.tunnel.token || store.tunnel.token.trim().length < 16) {
      ElMessage.warning('请先生成 frps 认证 token（至少 16 位），再复制安装脚本')
      return
    }
    const text = await frpsInstallScript(store.tunnel.serverPort, store.tunnel.token, store.tunnel.dashboardPort)
    await navigator.clipboard.writeText(text)
    ElMessage.success('frps 安装脚本已复制，在你的服务器上执行即可')
  } catch (e) {
    ElMessage.error(e instanceof Error ? e.message : String(e))
  }
}

const options = computed(() =>
  store.instances
    .filter((i) => i.state === 'running')
    .map((i) => ({ label: `${i.name}（:${i.hostPort}）`, value: i.appKey })),
)

const addrOf = (c: { mode: string; remotePort?: number; domain?: string; localPort: number }) =>
  c.mode === 'tcp' ? `${serverIp.value}:${c.remotePort}` : `https://${c.domain}`

function addChannel() {
  if (!form.appKey) {
    ElMessage.warning('先选一个应用')
    return
  }
  const inst = store.instances.find((i) => i.appKey === form.appKey)
  store.addChannel({
    appName: inst?.name ?? form.appKey,
    mode: form.mode,
    localPort: inst?.hostPort ?? 0,
    remotePort: form.mode === 'tcp' ? form.remotePort : undefined,
    domain: form.mode === 'http' ? `${form.subdomain || form.appKey}.example.com` : undefined,
  })
  dialog.value = false
  ElMessage.success('通道已创建')
}
</script>

<template>
  <div>
    <PageHeader
      title="内网穿透"
      subtitle="frp 是开源项目，通道跑在你自己填的服务器上 —— 我们不中转、不代理、不代办备案"
    >
      <template #actions>
        <el-button @click="helpOpen = true">穿透怎么做</el-button>
        <el-button type="primary" @click="dialog = true">
          <el-icon style="margin-right: 4px"><Plus /></el-icon>新增通道
        </el-button>
      </template>
    </PageHeader>

    <!-- frps 状态 -->
    <section class="frps np-card">
      <div class="frps__left">
        <div class="frps__icon" :class="{ 'is-off': !frpsOnline }">
          <el-icon :size="20"><Connection /></el-icon>
        </div>
        <div>
          <div class="frps__title">
            云服务器 frps
            <span class="np-tag" :class="frpsOnline ? 'np-tag--success' : 'np-tag--warning'">
              {{ frpsOnline ? '已连接' : '未连接' }}
            </span>
          </div>
          <div class="frps__sub np-mono">{{ serverIp }}:{{ frpsPort }} · TLS 已开启 · 端口池 10000-19999</div>
        </div>
      </div>
      <div class="np-row np-gap-8">
        <el-button @click="copyFrpsScript">复制 frps 安装脚本</el-button>
        <el-button :icon="Refresh" @click="refreshTunnel">检测连接</el-button>
      </div>
    </section>

    <!-- frpc 配置 + 部署 -->
    <section class="np-card tablecard">
      <div class="tablecard__head">
        <span class="tablecard__title">frpc（跑在 NAS 上）</span>
        <span class="np-muted" style="font-size: var(--np-fs-sm)">
          {{ tunnelState ? tunnelState.split('\n')[0] : '未部署' }}
        </span>
      </div>
      <div class="np-config">
        <label class="np-field">
          <span>frps 地址</span>
          <el-input v-model="store.tunnel.serverAddr" size="small" placeholder="你的云服务器 IP 或域名" />
        </label>
        <label class="np-field">
          <span>frps 端口</span>
          <el-input-number v-model="store.tunnel.serverPort" :min="1" :max="65535" size="small" controls-position="right" />
        </label>
        <label class="np-field">
          <span>认证 token</span>
          <el-input v-model="store.tunnel.token" size="small" placeholder="与服务端 auth.token 一致" />
        </label>
        <label class="np-field">
          <span>管理面板端口</span>
          <el-input-number v-model="store.tunnel.dashboardPort" :min="1" :max="65535" size="small" controls-position="right" />
        </label>
      </div>
      <div class="frpc-actions">
        <div class="np-row np-gap-8">
          <el-button type="primary" :loading="deploying" @click="deployTunnel">部署到 NAS</el-button>
          <el-button @click="stopTunnel">停止 frpc</el-button>
        </div>
        <p class="frpc-hint">
          会把当前 {{ store.channels.length }} 个通道写进 frpc.toml，并重启 NAS 上的 frpc 容器。
        </p>
      </div>
      <pre v-if="tunnelState" class="np-log">{{ tunnelState }}</pre>
    </section>

    <!-- 通道表 -->
    <section class="np-card tablecard">
      <div class="tablecard__head">
        <span class="tablecard__title">通道（{{ store.channels.length }}）</span>
        <span class="np-muted" style="font-size: var(--np-fs-sm)">TCP 方式不需要域名；域名方式需要你自己的域名并完成备案</span>
      </div>
      <el-table :data="store.channels" style="width: 100%">
        <el-table-column prop="appName" label="应用" min-width="140" />
        <el-table-column label="方式" width="120">
          <template #default="{ row }">
            <span class="np-tag">{{ row.mode === 'tcp' ? 'TCP 端口' : '域名 HTTPS' }}</span>
          </template>
        </el-table-column>
        <el-table-column label="访问地址" min-width="240">
          <template #default="{ row }">
            <span class="np-mono">{{ addrOf(row) }}</span>
          </template>
        </el-table-column>
        <el-table-column label="本地端口" width="110">
          <template #default="{ row }">
            <span class="np-mono">:{{ row.localPort }}</span>
          </template>
        </el-table-column>
        <el-table-column label="状态" width="100">
          <template #default="{ row }">
            <span class="np-tag" :class="row.status === 'online' ? 'np-tag--success' : 'np-tag--warning'">
              {{ row.status === 'online' ? '在线' : '离线' }}
            </span>
          </template>
        </el-table-column>
        <el-table-column label="操作" width="90" align="right">
          <template #default="{ row }">
            <el-button text size="small" type="danger" @click="store.removeChannel(row.id)">删除</el-button>
          </template>
        </el-table-column>
      </el-table>
    </section>

    <!-- 提示 -->
    <div class="tips">
      <div class="tips__item">
        <el-icon :size="14" color="var(--np-warning)"><WarningFilled /></el-icon>
        <span>不要把 NAS 的 SSH 端口或管理页面映射到公网，风险很高。</span>
      </div>
      <div class="tips__item">
        <el-icon :size="14" color="var(--np-primary)"><InfoFilled /></el-icon>
        <span>域名方式需要在你的域名服务商处添加 A 记录，并在境内完成备案；不满足时用 TCP 方式即可。</span>
      </div>
    </div>

    <!-- 教程（就在当前页打开，不跳走） -->
    <el-dialog v-model="helpOpen" title="内网穿透怎么做" width="700px" top="8vh" align-center>
      <DocPanel app-key="frp" />
      <template #footer>
        <el-button @click="helpOpen = false">知道了</el-button>
      </template>
    </el-dialog>

    <!-- 新增通道 -->
    <el-dialog v-model="dialog" title="新增穿透通道" width="520px">
      <el-form label-width="96px" label-position="left">
        <el-form-item label="应用">
          <el-select v-model="form.appKey" placeholder="选择运行中的应用" style="width: 100%">
            <el-option v-for="o in options" :key="o.value" :label="o.label" :value="o.value" />
          </el-select>
        </el-form-item>
        <el-form-item label="方式">
          <el-radio-group v-model="form.mode">
            <el-radio-button value="tcp">TCP 端口（推荐）</el-radio-button>
            <el-radio-button value="http">域名 + HTTPS</el-radio-button>
          </el-radio-group>
        </el-form-item>
        <el-form-item v-if="form.mode === 'tcp'" label="远端端口">
          <el-input-number v-model="form.remotePort" :min="10000" :max="19999" :controls="false" />
          <div class="form-hint">访问地址：http://{{ serverIp }}:{{ form.remotePort }}</div>
        </el-form-item>
        <template v-else>
          <el-form-item label="子域名">
            <el-input v-model="form.subdomain" placeholder="例如 immich">
              <template #append>.example.com</template>
            </el-input>
            <div class="form-hint">需要你的域名已解析到这台服务器，且 80/443 端口已放行。</div>
          </el-form-item>
        </template>
      </el-form>
      <template #footer>
        <el-button @click="dialog = false">取消</el-button>
        <el-button type="primary" @click="addChannel">创建通道</el-button>
      </template>
    </el-dialog>
  </div>
</template>

<style scoped>
.frps {
  padding: 16px 18px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  margin-bottom: 14px;
}
.frps__left {  display: flex;
  align-items: center;
  gap: 12px;
}
.frps__icon {
  width: 40px;
  height: 40px;
  border-radius: 11px;
  background: var(--np-success-weak);
  color: var(--np-success);
  display: flex;
  align-items: center;
  justify-content: center;
}
.frpc-actions {
  margin-top: 14px;
  padding-top: 14px;
  border-top: 1px solid var(--np-line);
}
.frpc-hint {
  margin: 10px 0 0;
  font-size: var(--np-fs-sm);
  line-height: 1.7;
  color: var(--np-text-3);
}
.np-config {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(190px, 1fr));
  gap: 10px;
  padding: 12px 16px 0;
}
.np-field {
  display: flex;
  flex-direction: column;
  gap: 5px;
  font-size: var(--np-fs-xs);
  color: var(--np-text-4);
}
.np-log {
  margin: 12px 16px 14px;
  max-height: 160px;
  overflow: auto;
  padding: 10px 12px;
  border-radius: 8px;
  background: var(--np-code-bg);
  color: var(--np-code-text);
  font-family: 'Cascadia Mono', Consolas, monospace;
  font-size: var(--np-fs-xs);
  line-height: 1.7;
  white-space: pre-wrap;
}
.frps__icon.is-off {
  background: var(--np-warning-weak);
  color: var(--np-warning);
}
.frps__title {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: var(--np-fs-lg);
  font-weight: 650;
}
.frps__sub {
  font-size: var(--np-fs-sm);
  color: var(--np-text-3);
  margin-top: 2px;
}

.tablecard {
  padding: 16px 18px 6px;
}
.tablecard__head {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: 12px;
  margin-bottom: 12px;
}
.tablecard__title {
  font-size: var(--np-fs-md);
  font-weight: 650;
}

.tips {
  margin-top: 14px;
  display: flex;
  flex-direction: column;
  gap: 6px;
}
.tips__item {
  display: flex;
  align-items: flex-start;
  gap: 6px;
  font-size: var(--np-fs-sm);
  color: var(--np-text-3);
  line-height: 1.7;
}
.form-hint {
  margin-top: 6px;
  font-size: var(--np-fs-xs);
  color: var(--np-text-3);
  line-height: 1.6;
}
</style>
