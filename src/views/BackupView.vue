<script setup lang="ts">
import { computed, onMounted, reactive, ref } from 'vue'
import { ElMessage } from 'element-plus'
import PageHeader from '@/components/PageHeader.vue'
import StatCard from '@/components/StatCard.vue'
import { usePanelStore } from '@/stores/panel'
import { isDesktop } from '@/services/bridge'
import { useRouter } from 'vue-router'
import type { BackupRecord } from '@/types'

const store = usePanelStore()
const router = useRouter()

/** 备份 / 恢复 / 迁移是 Plus 权益 */
const canUse = computed(() => store.isPlus)

onMounted(async () => {
  if (!isDesktop()) return
  try {
    await store.refreshBackups()
  } catch {
    /* 还没连 NAS 或被拒绝，按空列表展示 */
  }
})

const kind = ref<BackupRecord['kind']>('data')
const kinds = [
  { value: 'config' as const, label: '仅配置', desc: 'compose 与参数，秒级完成，体积 20MB 内' },
  { value: 'data' as const, label: '配置 + 数据卷', desc: '推荐。含各应用数据，媒体库另算' },
  { value: 'full' as const, label: '全量（含媒体）', desc: '体积大、耗时长，建议闲时做' },
]

const backupDir = ref(store.backupDir)

const target = reactive({
  ip: '',
  sshPort: 10000,
  user: '',
  password: store.nas.password || '',
  dataRoot: store.nas.dataRoot || '/data/docker',
})

const restoring = ref<BackupRecord | null>(null)
const restoreOpen = computed({
  get: () => !!restoring.value,
  set: (v) => {
    if (!v) restoring.value = null
  },
})

function sizeMb(s: string): number {
  const n = parseFloat(s)
  if (Number.isNaN(n)) return 0
  if (s.includes('TB')) return n * 1024 * 1024
  if (s.includes('GB')) return n * 1024
  return n
}

function fmtMb(mb: number): string {
  if (mb >= 1024 * 1024) return `${(mb / 1024 / 1024).toFixed(1)} TB`
  if (mb >= 1024) return `${(mb / 1024).toFixed(1)} GB`
  return `${Math.round(mb)} MB`
}

const totalSize = computed(() => fmtMb(store.backups.reduce((a, b) => a + sizeMb(b.size), 0)))
const latest = computed(() => store.backups[0]?.createdAt ?? '还没有备份')

const stats = computed(() => [
  { label: '备份数量', value: store.backups.length, sub: '默认保留最近 10 份', tone: 'primary' as const, icon: 'Files' },
  { label: '最近备份', value: store.backups.length ? '已就绪' : '无', sub: latest.value, tone: 'success' as const, icon: 'Clock' },
  { label: '占用空间', value: totalSize.value, sub: '不含媒体库时很小', tone: 'warning' as const, icon: 'FolderOpened' },
])

const kindLabel = (k: BackupRecord['kind']) =>
  k === 'config' ? '仅配置' : k === 'data' ? '配置 + 数据卷' : '全量'

async function startBackup() {
  store.backupDir = backupDir.value
  if (isDesktop()) {
    try {
      await store.realBackup(kind.value)
      ElMessage.success('备份已开始，进度在「任务中心」')
    } catch (e) {
      ElMessage.error(e instanceof Error ? e.message : String(e))
    }
    return
  }
  store.runBackup(kind.value)
  ElMessage.success('已开始备份，进度在「任务中心」')
}

async function startRestore() {
  if (!restoring.value) return
  const rec = restoring.value
  restoring.value = null
  if (rec.file) {
    try {
      await store.restoreReal(rec)
      ElMessage.success('恢复完成')
    } catch (e) {
      ElMessage.error(e instanceof Error ? e.message : String(e))
    }
    return
  }
  store.restoreBackup(rec)
}

function startMigrate() {
  if (!target.ip) {
    ElMessage.warning('先填目标 NAS 的地址')
    return
  }
  store.migrateTo({ ...target })
}
</script>

<template>
  <div>
    <PageHeader title="备份与迁移" subtitle="整套配置和数据卷打成一个包；换 NAS 也能整机搬过去">
      <template #actions>
        <span class="np-tag np-tag--plus">Plus 权益</span>
      </template>
    </PageHeader>

    <div v-if="!canUse" class="np-card plus-gate">
      <div>
        <b>备份 / 恢复 / 迁移是 Plus 权益</b>
        <p>基础版可以先浏览与安装基础模板；升级 Plus 后可一键备份、换 NAS 迁移，并解锁全部 Plus 模板与镜像加速。</p>
      </div>
      <el-button type="primary" @click="router.push('/subscription')">了解 Plus</el-button>
    </div>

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
      <div class="pathcard np-card">
        <div class="pathcard__label">备份位置</div>
        <div class="pathcard__path np-mono">{{ backupDir }}</div>
        <div class="pathcard__sub">在 NAS 数据根目录下，可用文件管理器直接看到</div>
      </div>
    </div>

    <div class="cols">
      <!-- 一键备份 -->
      <section class="np-card block">
        <div class="block__title">一键备份</div>
        <div class="kinds">
          <label v-for="k in kinds" :key="k.value" class="kind" :class="{ 'is-active': kind === k.value }">
            <input v-model="kind" type="radio" :value="k.value" />
            <div>
              <b>{{ k.label }}</b>
              <span>{{ k.desc }}</span>
            </div>
          </label>
        </div>

        <div class="field">
          <span class="field__label">保存到</span>
          <el-input v-model="backupDir" size="default" class="mono" />
        </div>

        <div class="note">
          <el-icon :size="13"><InfoFilled /></el-icon>
          备份不会停止容器，运行中的应用可能有极少量的数据不一致；做全量备份建议在没人用时进行。
        </div>

        <el-button type="primary" style="width: 100%; margin-top: 14px" :disabled="!canUse" @click="startBackup">
          <el-icon style="margin-right: 5px"><Download /></el-icon>开始备份
        </el-button>
      </section>

      <!-- 换 NAS 迁移 -->
      <section class="np-card block">
        <div class="block__title">换 NAS 迁移</div>

        <div class="steps">
          <div class="step"><i>1</i>填目标 NAS</div>
          <div class="step"><i>2</i>生成并上传迁移包</div>
          <div class="step"><i>3</i>目标端还原启动</div>
        </div>

        <div class="form">
          <label class="field field--half">
            <span class="field__label">目标 NAS 地址</span>
            <el-input v-model="target.ip" placeholder="192.168.1.120" />
          </label>
          <label class="field field--small">
            <span class="field__label">SSH 端口</span>
            <el-input-number v-model="target.sshPort" :min="1" :max="65535" :controls="false" style="width: 100%" />
          </label>
          <label class="field field--half">
            <span class="field__label">用户名</span>
            <el-input v-model="target.user" placeholder="与旧 NAS 相同即可" />
          </label>
          <label class="field field--half">
            <span class="field__label">SSH 密码</span>
            <el-input v-model="target.password" type="password" show-password placeholder="目标 NAS 密码" />
          </label>
          <label class="field field--half">
            <span class="field__label">目标数据目录</span>
            <el-input v-model="target.dataRoot" class="mono" />
          </label>
        </div>

        <div class="note">
          <el-icon :size="13"><InfoFilled /></el-icon>
          迁移只是把配置和数据复制过去，<b>不会删除旧 NAS 上的任何东西</b>；装完确认没问题再手动清理旧机。
        </div>

        <el-button type="primary" plain style="width: 100%; margin-top: 14px" :disabled="!canUse" @click="startMigrate">
          <el-icon style="margin-right: 5px"><Switch /></el-icon>开始迁移
        </el-button>
      </section>
    </div>

    <!-- 备份列表 -->
    <section class="np-card block block--table">
      <div class="block__title">
        备份记录
        <span class="np-muted">{{ store.backups.length }} 份</span>
      </div>

      <el-table v-if="store.backups.length" :data="store.backups">
        <el-table-column label="名称" min-width="260">
          <template #default="{ row }">
            <div class="bk__name np-mono">{{ row.name }}</div>
            <div class="bk__contents">
              <span v-for="c in row.contents" :key="c" class="np-tag">{{ c }}</span>
            </div>
          </template>
        </el-table-column>
        <el-table-column label="类型" width="140">
          <template #default="{ row }">
            <span class="np-tag" :class="row.kind === 'full' ? 'np-tag--warning' : 'np-tag--primary'">
              {{ kindLabel(row.kind) }}
            </span>
          </template>
        </el-table-column>
        <el-table-column prop="createdAt" label="时间" width="150" />
        <el-table-column prop="size" label="大小" width="100" />
        <el-table-column label="操作" width="150" align="right">
          <template #default="{ row }">
            <el-button text size="small" type="primary" :disabled="!canUse" @click="restoring = row">恢复</el-button>
            <el-button text size="small" type="danger" @click="store.deleteBackup(row.id)">删除</el-button>
          </template>
        </el-table-column>
      </el-table>

      <div v-else class="empty">还没有备份，点上面的「开始备份」做第一份</div>
    </section>

    <!-- 恢复确认 -->
    <el-dialog v-model="restoreOpen" title="从备份恢复" width="480px" align-center>
      <p style="margin-top: 0">
        将用备份 <b class="np-mono">{{ restoring?.name }}</b>（{{ restoring?.createdAt }}）覆盖当前配置与数据。
      </p>
      <div class="danger">
        <el-icon :size="14"><WarningFilled /></el-icon>
        恢复会先停止 {{ store.instances.length }} 个容器，期间这些应用不可用；备份之后产生的数据会丢失。
      </div>
      <template #footer>
        <el-button @click="restoring = null">取消</el-button>
        <el-button type="danger" @click="startRestore">确认恢复</el-button>
      </template>
    </el-dialog>
  </div>
</template>

<style scoped>
.stats {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr)) 1.4fr;
  gap: 10px;
  margin-bottom: 12px;
}
.pathcard {
  padding: 14px;
  display: flex;
  flex-direction: column;
  justify-content: center;
}
.pathcard__label {
  font-size: var(--np-fs-xs);
  color: var(--np-text-3);
}
.pathcard__path {
  margin-top: 2px;
  font-size: var(--np-fs-sm);
  color: var(--np-text-2);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.pathcard__sub {
  font-size: var(--np-fs-xs);
  color: var(--np-text-4);
  margin-top: 1px;
}

.cols {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 12px;
  margin-bottom: 12px;
}
.block {
  padding: 18px;
}
.block--table {
  padding: 18px 18px 6px;
}
.block__title {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: var(--np-fs-md);
  font-weight: 600;
  color: var(--np-text);
  margin-bottom: 14px;
}
.block__title .np-muted {
  font-weight: 400;
  font-size: var(--np-fs-sm);
}

/* 备份类型选择 */
.kinds {
  display: flex;
  flex-direction: column;
  gap: 6px;
  margin-bottom: 14px;
}
.kind {
  display: flex;
  gap: 9px;
  align-items: flex-start;
  padding: 10px 12px;
  border-radius: 9px;
  border: 1px solid var(--np-line);
  background: var(--np-fill-a);
  cursor: pointer;
  transition: all 0.15s ease;
}
.kind:hover {
  border-color: var(--np-line-strong);
}
.kind.is-active {
  border-color: var(--np-primary-line);
  background: var(--np-primary-weak);
}
.kind input {
  margin-top: 3px;
  accent-color: var(--np-primary);
}
.kind b {
  display: block;
  font-size: var(--np-fs-sm);
  font-weight: 600;
  color: var(--np-text);
}
.kind span {
  display: block;
  font-size: var(--np-fs-xs);
  color: var(--np-text-3);
  margin-top: 1px;
  line-height: 1.55;
}

.field {
  display: flex;
  flex-direction: column;
  gap: 6px;
}
.field__label {
  font-size: var(--np-fs-sm);
  font-weight: 500;
  color: var(--np-text-2);
}
.mono :deep(.el-input__inner) {
  font-family: 'Cascadia Mono', Consolas, monospace;
  font-size: var(--np-fs-sm);
}

.note {
  display: flex;
  gap: 6px;
  align-items: flex-start;
  margin-top: 12px;
  font-size: var(--np-fs-xs);
  line-height: 1.7;
  color: var(--np-text-3);
}
.note .el-icon {
  margin-top: 3px;
  flex-shrink: 0;
  color: var(--np-text-4);
}
.note b {
  color: var(--np-text-2);
  font-weight: 600;
}

/* 迁移步骤 */
.steps {
  display: flex;
  gap: 6px;
  margin-bottom: 14px;
}
.step {
  flex: 1;
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 7px 9px;
  border-radius: 8px;
  background: var(--np-fill-a);
  border: 1px solid var(--np-line);
  font-size: var(--np-fs-xs);
  color: var(--np-text-2);
}
.step i {
  width: 16px;
  height: 16px;
  border-radius: 50%;
  background: var(--np-primary-weak);
  color: var(--np-primary-text);
  font-style: normal;
  font-size: var(--np-fs-xs);
  display: flex;
  align-items: center;
  justify-content: center;
  flex-shrink: 0;
}

.form {
  display: grid;
  grid-template-columns: 1.6fr 1fr;
  gap: 12px;
}
.field--half {
  grid-column: span 1;
}

.bk__name {
  font-size: var(--np-fs-sm);
  color: var(--np-text);
}
.bk__contents {
  display: flex;
  flex-wrap: wrap;
  gap: 4px;
  margin-top: 4px;
}
.danger {
  display: flex;
  gap: 7px;
  align-items: flex-start;
  padding: 10px 12px;
  border-radius: 9px;
  background: var(--np-danger-weak);
  color: var(--np-danger-text);
  font-size: var(--np-fs-sm);
  line-height: 1.65;
}
.empty {
  padding: 30px;
  text-align: center;
  font-size: var(--np-fs-sm);
  color: var(--np-text-3);
}
.plus-gate {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  padding: 16px 20px;
  margin-bottom: 14px;
}
.plus-gate p {
  margin: 4px 0 0;
  font-size: var(--np-fs-sm);
  color: var(--np-text-3);
}
</style>
