<script setup lang="ts">
import { computed } from 'vue'
import { ElMessage } from 'element-plus'
import { CopyDocument } from '@element-plus/icons-vue'
import PageHeader from '@/components/PageHeader.vue'
import { usePanelStore } from '@/stores/panel'

const store = usePanelStore()

/** 授权设备：有真实激活信息就展示它，否则展示本机 NAS（不再用写死的假数据） */
const devices = computed(() => {
  if (store.license.devices.length) return store.license.devices
  if (!store.nas.ip && !store.licenseInfo) return []
  return [
    {
      id: 'local',
      name: '本机 NAS',
      ip: store.nas.ip || '—',
      machineId: store.licenseInfo?.machineId || '未激活',
      active: true,
    },
  ]
})

const planName = computed(() => (store.isPlus ? 'Plus 年费版' : '基础版 · 买断'))
// 一个授权码只绑 1 台 NAS（不做多设备）
const deviceLimit = computed(() => 1)

/** 权益清单，与方案一致：不含人工工单、不含巡检报告 */
const benefits = [
  { title: 'Plus 模板库（46 个）', desc: 'AI、监控、数据库等进阶模板，永久专属，不进入基础版', plus: true },
  { title: '套件编排', desc: '影音一条龙、家庭数据、数据守护', plus: true },
  { title: '备份 / 恢复 / 迁移', desc: '配置与数据卷快照、打包恢复、换 NAS 迁移', plus: true },
  { title: '镜像加速', desc: 'Docker Hub 镜像走 NasPanel 缓存，8443 需 Plus 授权', plus: true },
  { title: '模板更新 12 个月', desc: '一年内新增模板同步；到期后按基础版继续使用', plus: true },
  { title: '软件与基础模板库', desc: '2641 个基础模板、教程、内网穿透，1 台 NAS，永久使用', plus: false, base: true },
]

const records = [
  { date: '2026-11-30', item: '激活 Plus 年费版（内测）', status: '生效中' },
  { date: '2026-11-30', item: '绑定设备：极空间 Z4 Pro（8F2A-71C4）', status: '完成' },
]

async function copyCode() {
  try {
    await navigator.clipboard.writeText(store.license.code)
    ElMessage.success('授权码已复制')
  } catch {
    ElMessage.warning('复制失败，请手动选中')
  }
}

function renew() {
  ElMessage.info('续费价格这次没定，内测结束后在客户端里公布；到期前 30 天会提醒')
}
</script>

<template>
  <div>
    <PageHeader title="管理订阅" subtitle="授权绑定 NAS，不绑电脑；换电脑不用换绑" />

    <!-- 当前方案 -->
    <section class="plan np-card" :class="{ 'plan--plus': store.isPlus }">
      <div class="plan__main">
        <div class="plan__badge">
          <el-icon :size="18"><Star /></el-icon>
        </div>
        <div class="plan__text">
          <div class="plan__name">
            {{ planName }}
            <span class="np-tag" :class="store.isPlus ? 'np-tag--plus' : 'np-tag--success'">
              {{ store.isPlus ? '生效中' : '永久有效' }}
            </span>
          </div>
          <div class="plan__meta">
            <span v-if="store.isPlus">模板更新至 {{ store.license.plusUntil }}</span>
            <span v-else>基础模板库永久下载，可导出离线包</span>
            <span class="plan__dot" />
            <span>授权码 <b class="np-mono">{{ store.license.code }}</b></span>
          </div>
        </div>
        <div class="plan__actions">
          <el-button @click="copyCode"><el-icon style="margin-right: 4px"><CopyDocument /></el-icon>复制授权码</el-button>
          <el-button type="primary" @click="renew">{{ store.isPlus ? '续费' : '升级 Plus' }}</el-button>
        </div>
      </div>

      <div class="plan__stats">
        <div class="pstat">
          <span>授权设备</span>
          <b>{{ devices.length }} / {{ deviceLimit }}</b>
        </div>
        <div class="pstat">
          <span>激活日期</span>
          <b>{{ store.license.activatedAt }}</b>
        </div>
        <div class="pstat">
          <span>{{ store.isPlus ? '更新截止' : '授权类型' }}</span>
          <b>{{ store.isPlus ? store.license.plusUntil : '永久' }}</b>
        </div>
      </div>
    </section>

    <div class="cols">
      <!-- 权益 -->
      <section class="np-card block">
        <div class="block__title">包含的权益</div>
        <div v-for="b in benefits" :key="b.title" class="benefit">
          <el-icon :size="14" class="benefit__icon" :class="b.plus && !store.isPlus ? 'is-off' : ''">
            <CircleCheck v-if="!b.plus || store.isPlus" />
            <Lock v-else />
          </el-icon>
          <div class="np-grow">
            <div class="benefit__title">
              {{ b.title }}
              <span v-if="b.base" class="np-tag">两档都有</span>
              <span v-else-if="!store.isPlus" class="np-tag np-tag--plus">Plus</span>
            </div>
            <div class="benefit__desc">{{ b.desc }}</div>
          </div>
        </div>
        <p class="block__note">
          不含人工工单、远程协助与巡检报告 —— 我们只提供软件与模板，不提供人工服务。
        </p>
      </section>

      <!-- 设备 -->
      <section class="np-card block">
        <div class="block__title">
          授权设备
          <span class="np-muted">{{ devices.length }} / {{ deviceLimit }}</span>
        </div>
        <div v-if="!devices.length" class="np-muted" style="font-size: var(--np-fs-sm)">还没有绑定设备，激活后会自动出现</div>
        <div v-for="d in devices" :key="d.id" class="device">
          <div class="device__main">
            <div class="device__name">{{ d.name }}</div>
            <div class="device__meta np-mono">{{ d.ip }} · 机器码 {{ d.machineId }}</div>
          </div>
          <span class="np-tag np-tag--success">{{ d.active ? '使用中' : '已停用' }}</span>
        </div>
        <el-button size="small" plain style="margin-top: 12px" @click="ElMessage.info('换绑：每年 1 次自助换绑，换 NAS 时用')">
          换绑 NAS
        </el-button>
        <div class="block__note">换 NAS 才需要换绑；换电脑不用，授权跟的是 NAS。</div>
      </section>
    </div>

    <!-- 到期规则 -->
    <section class="np-card block">
      <div class="block__title">到期后会怎样</div>
      <div class="rules">
        <div class="rule"><el-icon :size="13"><CircleCheck /></el-icon>已安装的应用继续运行，我们不会远程停用任何容器</div>
        <div class="rule"><el-icon :size="13"><CircleCheck /></el-icon>本地已下载的模板与离线包继续可用</div>
        <div class="rule rule--warn"><el-icon :size="13"><InfoFilled /></el-icon>失去 Plus 新模板与套件更新、新增域名通道</div>
        <div class="rule"><el-icon :size="13"><CircleCheck /></el-icon>域名通道的 HTTPS 证书由你自己的服务器续期，不会因订阅到期失效</div>
      </div>
    </section>

    <!-- 记录 -->
    <section class="np-card block">
      <div class="block__title">记录</div>
      <el-table :data="records">
        <el-table-column prop="date" label="日期" width="140" />
        <el-table-column prop="item" label="事项" />
        <el-table-column prop="status" label="状态" width="110">
          <template #default="{ row }">
            <span class="np-tag np-tag--success">{{ row.status }}</span>
          </template>
        </el-table-column>
      </el-table>
    </section>
  </div>
</template>

<style scoped>
.plan {
  padding: 20px;
  margin-bottom: 12px;
}
.plan--plus {
  background:
    linear-gradient(160deg, var(--np-plus-weak), transparent 60%),
    var(--np-card-top),
    var(--np-surface);
  border-color: var(--np-plus-weak);
}
.plan__main {
  display: flex;
  align-items: center;
  gap: 14px;
}
.plan__badge {
  width: 44px;
  height: 44px;
  border-radius: 12px;
  display: flex;
  align-items: center;
  justify-content: center;
  color: var(--np-plus);
  background: var(--np-plus-weak);
  border: 1px solid var(--np-plus-weak);
}
.plan__name {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: var(--np-fs-xl);
  font-weight: 650;
  color: var(--np-text);
}
.plan__meta {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-top: 4px;
  font-size: var(--np-fs-sm);
  color: var(--np-text-3);
}
.plan__dot {
  width: 3px;
  height: 3px;
  border-radius: 50%;
  background: var(--np-text-4);
}
.plan__meta b {
  color: var(--np-text-2);
  font-weight: 500;
}
.plan__actions {
  margin-left: auto;
  display: flex;
  gap: 8px;
}
.plan__stats {
  display: flex;
  gap: 28px;
  margin-top: 18px;
  padding-top: 14px;
  border-top: 1px solid var(--np-line);
}
.pstat {
  display: flex;
  flex-direction: column;
  gap: 2px;
}
.pstat span {
  font-size: var(--np-fs-xs);
  color: var(--np-text-3);
}
.pstat b {
  font-size: var(--np-fs-lg);
  font-weight: 600;
  color: var(--np-text);
}

.cols {
  display: grid;
  grid-template-columns: 1.25fr 1fr;
  gap: 12px;
  margin-bottom: 12px;
}
.block {
  padding: 18px;
  margin-bottom: 12px;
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

.benefit {
  display: flex;
  gap: 10px;
  padding: 7px 0;
}
.benefit__icon {
  color: var(--np-success);
  margin-top: 2px;
  flex-shrink: 0;
}
.benefit__icon.is-off {
  color: var(--np-text-4);
}
.benefit__title {
  display: flex;
  align-items: center;
  gap: 7px;
  font-size: var(--np-fs-md);
  color: var(--np-text);
}
.benefit__desc {
  font-size: var(--np-fs-xs);
  color: var(--np-text-3);
  margin-top: 1px;
  line-height: 1.6;
}
.block__note {
  margin: 12px 0 0;
  font-size: var(--np-fs-xs);
  line-height: 1.7;
  color: var(--np-text-4);
}

.device {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 10px;
  border-radius: 9px;
  background: var(--np-fill-a);
  border: 1px solid var(--np-line);
}
.device__name {
  font-size: var(--np-fs-md);
  color: var(--np-text);
}
.device__meta {
  font-size: var(--np-fs-xs);
  color: var(--np-text-3);
  margin-top: 2px;
}
.rules {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 8px 20px;
}
.rule {
  display: flex;
  align-items: flex-start;
  gap: 7px;
  font-size: var(--np-fs-sm);
  line-height: 1.7;
  color: var(--np-text-2);
}
.rule .el-icon {
  margin-top: 3px;
  color: var(--np-success);
  flex-shrink: 0;
}
.rule--warn .el-icon {
  color: var(--np-warning);
}

/* 交互：方案卡悬停/焦点反馈 */
.plan,
.pcard,
.tier {
  transition:
    transform var(--np-duration) var(--np-ease),
    border-color var(--np-duration) var(--np-ease),
    box-shadow var(--np-duration) var(--np-ease);
}
.plan:hover,
.pcard:hover,
.tier:hover {
  transform: translateY(-1px);
  border-color: var(--np-line-strong);
  box-shadow: var(--np-shadow-card);
}
.plan:focus-visible,
.pcard:focus-visible,
.tier:focus-visible {
  box-shadow: var(--np-focus-ring);
}

</style>
