<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { ElMessage } from 'element-plus'
import StoreCard from '@/components/StoreCard.vue'
import InstallDialog from '@/components/InstallDialog.vue'
import StatCard from '@/components/StatCard.vue'
import EmptyState from '@/components/EmptyState.vue'
import { usePanelStore } from '@/stores/panel'
import { openPageWindow } from '@/services/bridge'
import { PURCHASE_URL } from '@/data/links'
import type { AppDef } from '@/types'

const store = usePanelStore()

onMounted(() => {
  // 同步过仓库就用仓库模板；没有则保持内置
  void store.loadCatalog()
})
const category = ref('全部')
const sort = ref<'default' | 'name' | 'score'>('score')
const onlyVerified = ref(localStorage.getItem('np-only-verified') === '1')
const drawer = ref(false)
const current = ref<AppDef | null>(null)

const PAGE_SIZE = 60
const shown = ref(PAGE_SIZE)

const list = computed(() => {
  const kw = (store.keyword ?? '').trim().toLowerCase()
  const arr = store.catalog.filter((a) => {
    // 已知 NAS 架构时，只展示支持该架构的模板（架构未知的按 amd64 处理）
    const byArch = !store.nasArch || (a.arch.length ? a.arch.includes(store.nasArch) : store.nasArch === 'amd64')
    const byCat = category.value === '全部' || (a.category || '其他') === category.value
    const byKw = !kw || a.name.toLowerCase().includes(kw) || a.summary.includes(kw)
    const byVerified = !onlyVerified.value || a.verified === true
    return byArch && byCat && byKw && byVerified
  })
  if (sort.value === 'name') arr.sort((a, b) => a.name.localeCompare(b.name))
  if (sort.value === 'score') arr.sort((a, b) => (b.score ?? 0) - (a.score ?? 0))
  return arr
})

const visible = computed(() => list.value.slice(0, shown.value))

/** 分类从目录实际内容生成，保证各分类之和 = 模板总数 */
const categories = computed(() => {
  const counts = new Map<string, number>()
  for (const a of store.catalog) {
    const k = a.category || '其他'
    counts.set(k, (counts.get(k) ?? 0) + 1)
  }
  return ['全部', ...[...counts.entries()].sort((a, b) => b[1] - a[1]).map(([k]) => k)]
})

watch(onlyVerified, (v) => localStorage.setItem('np-only-verified', v ? '1' : '0'))

watch(
  [category, () => store.keyword, sort, onlyVerified],
  () => {
    shown.value = PAGE_SIZE
  },
)

const stats = computed(() => {
  const total = store.catalog.length
  const deployed = store.instances.length
  return [
    { label: '项目总数', value: total, sub: '云仓库模板', tone: 'primary' as const, icon: 'Files' },
    { label: '已部署', value: deployed, sub: `${store.runningCount} 个容器运行中`, tone: 'success' as const, icon: 'CircleCheck' },
    { label: '未部署', value: total - deployed, sub: '等待部署配置', tone: 'danger' as const, icon: 'Box' },
    { label: '运行异常', value: store.errorCount, sub: store.errorCount ? '需要处理' : '服务状态正常', tone: 'warning' as const, icon: 'WarningFilled' },
    { label: '运行容器', value: `${store.runningCount}/${store.instances.length}`, sub: '0 个未运行', tone: 'primary' as const, icon: 'Monitor' },
  ]
})

const plusCount = computed(() => store.catalog.filter((a) => a.tier === 'plus').length)

async function openPurchase() {
  try {
    await openPageWindow(PURCHASE_URL, '购买授权码')
  } catch (e) {
    ElMessage.error(e instanceof Error ? e.message : String(e))
  }
}

async function open(app: AppDef) {
  if (!store.catalogReady) {
    ElMessage.info('当前是模板目录预览，激活授权后才能安装')
    return
  }
  // 目录只有元数据：安装前按需下载这个模板的文件
  current.value = app
  const loading = ElMessage({ message: `正在准备 ${app.name}…`, duration: 0 })
  try {
    const full = await store.ensureAppDetail(app.key)
    current.value = full ?? app
    drawer.value = true
  } catch (e) {
    ElMessage.error(e instanceof Error ? e.message : String(e))
  } finally {
    loading.close()
  }
}

async function syncTemplates() {
  if (store.syncing) return
  try {
    const r = await store.syncRepo()
    ElMessage.success(
      `已同步 ${r.repoVersion}：共 ${r.total} 个模板，更新 ${r.changed.length} 个（下载 ${r.downloadedFiles} 个文件）`,
    )
  } catch (e) {
    ElMessage.error(e instanceof Error ? e.message : String(e))
  }
}
</script>

<template>
  <div>
    <!-- 顶部统计条带 -->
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
    </div>

    <!-- 筛选栏 -->
    <div class="filter">
      <div class="chips">
        <button
          v-for="c in categories"
          :key="c"
          class="chip"
          :class="{ 'is-active': category === c }"
          @click="category = c"
        >
          {{ c }}
        </button>
      </div>
      <div class="filter__right">
        <label class="verified-toggle">
          <el-switch v-model="onlyVerified" size="small" />
          <span>仅看已验证</span>
        </label>
        <span class="filter__count" :title="store.repo.version ? `仓库版本 ${store.repo.version}` : ''">
          共 {{ store.repo.total || store.catalog.length }} 个模板
        </span>
        <el-button size="small" :loading="store.syncing" @click="syncTemplates">同步模板</el-button>
        <el-select v-model="sort" size="small" style="width: 108px">
          <el-option label="热度排行" value="score" />
          <el-option label="默认排序" value="default" />
          <el-option label="按名称" value="name" />
        </el-select>
      </div>
    </div>

    <!-- 未激活：展示完整目录，但提示不可安装 -->
    <div v-if="!store.catalogReady" class="preview">
      <span>
        未激活：正在展示完整模板目录（{{ store.catalog.length }} 个<template v-if="plusCount">，其中
        {{ plusCount }} 个 Plus 专属</template>）。激活授权后即可一键安装。
      </span>
      <el-button size="small" type="primary" @click="openPurchase">激活 / 购买</el-button>
    </div>

    <!-- 应用网格 -->
    <div v-if="list.length" class="grid">
      <StoreCard
        v-for="app in visible"
        :key="app.key"
        :app="app"
        :installed="store.isInstalled(app.key)"
        @open="open"
      />
    </div>
    <div v-if="list.length > visible.length" class="more">
      <el-button size="small" @click="shown += PAGE_SIZE">
        加载更多（已显示 {{ visible.length }} / {{ list.length }}）
      </el-button>
    </div>
    <EmptyState v-else title="没有匹配的应用" desc="换个关键词，或选择「全部」分类看看" />

    <InstallDialog v-model="drawer" :app="current" />
  </div>
</template>

<style scoped>
.more {
  display: flex;
  justify-content: center;
  padding: 18px 0 8px;
}

.stats {
  display: grid;
  grid-template-columns: repeat(5, minmax(0, 1fr));
  gap: 10px;
  margin-bottom: 14px;
}

.preview {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  margin: 12px 0;
  padding: 10px 14px;
  border: 1px solid var(--np-line);
  border-radius: 10px;
  background: var(--np-fill-a);
  color: var(--np-text-2);
  font-size: var(--np-fs-sm);
}
.filter {
  display: flex;
  align-items: center;
  gap: 12px;
  margin-bottom: 12px;
}
.chips {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  flex: 1;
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
  box-shadow: 0 0 14px rgba(59, 130, 246, 0.16);
}
.verified-toggle {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  font-size: 12px;
  color: var(--np-text-2);
  cursor: pointer;
}

.filter__right {
  display: flex;
  align-items: center;
  gap: 10px;
  flex-shrink: 0;
}
.filter__count {
  font-size: var(--np-fs-xs);
  color: var(--np-text-4);
}

.grid {
  min-height: 60vh;
  align-items: start;
  align-content: start;
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(160px, 1fr));
  gap: 12px;
}
</style>
