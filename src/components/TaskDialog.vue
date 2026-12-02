<script setup lang="ts">
import { computed } from 'vue'
import { usePanelStore } from '@/stores/panel'

const store = usePanelStore()
const tasks = computed(() => store.tasks)

const statusText = (s: string) => (s === 'running' ? '进行中' : s === 'success' ? '已完成' : '失败')
const statusType = (s: string) => (s === 'running' ? 'primary' : s === 'success' ? 'success' : 'danger')
</script>

<template>
  <el-dialog v-model="store.taskDrawerOpen" @open="store.markTasksRead()" title="任务中心" width="640px" top="8vh" align-center class="task-dialog">
    <div v-if="!tasks.length" class="task-empty">
      <el-icon :size="34" color="var(--np-text-4)"><Clock /></el-icon>
      <p>还没有任务</p>
      <span>安装、卸载、重启都会在这里显示进度</span>
    </div>

    <div v-for="t in tasks" :key="t.id" class="task">
      <div class="task__head">
        <div class="np-grow">
          <div class="task__title">{{ t.title }}</div>
          <div v-if="t.subtitle" class="task__sub">{{ t.subtitle }}</div>
        </div>
        <el-tag :type="statusType(t.status)" size="small" effect="light" round>
          {{ statusText(t.status) }}
        </el-tag>
      </div>

      <el-progress
        :percentage="t.progress"
        :stroke-width="6"
        :status="t.status === 'error' ? 'exception' : t.status === 'success' ? 'success' : undefined"
        :show-text="false"
        style="margin: 10px 0"
      />

      <div class="task__log">
        <div v-for="(line, i) in t.logs" :key="i" class="task__line">
          <span class="task__prompt">›</span>{{ line }}
        </div>
        <div v-if="t.status === 'running'" class="task__line task__line--cursor">▍</div>
      </div>

      <div v-if="t.nextAction" class="task__next">
        <el-icon :size="14"><InfoFilled /></el-icon>
        <span>{{ t.nextAction }}</span>
      </div>
    </div>

    <template #footer>
      <el-button @click="store.taskDrawerOpen = false">关闭</el-button>
    </template>
  </el-dialog>
</template>

<style scoped>
.task-empty {
  padding: 40px 0;
  text-align: center;
  color: var(--np-text-3);
}
.task-empty p {
  margin: 10px 0 2px;
  color: var(--np-text-2);
  font-weight: 600;
}
.task-empty span {
  font-size: var(--np-fs-sm);
}

.task {
  padding: 12px 0 14px;
  border-bottom: 1px solid var(--np-line);
}
.task:last-child {
  border-bottom: none;
  padding-bottom: 0;
}
.task__head {
  display: flex;
  align-items: flex-start;
  gap: 10px;
}
.task__title {
  font-size: var(--np-fs-md);
  font-weight: 600;
  color: var(--np-text);
}
.task__sub {
  font-size: var(--np-fs-sm);
  color: var(--np-text-3);
  margin-top: 1px;
}
.task__log {
  background: var(--np-code-bg);
  border: 1px solid var(--np-line);
  border-radius: 8px;
  padding: 10px 12px;
  max-height: 168px;
  overflow-y: auto;
  font-family: 'Cascadia Mono', Consolas, monospace;
  font-size: var(--np-fs-xs);
  line-height: 1.75;
  color: var(--np-code-text);
}
.task__prompt {
  color: var(--np-code-dim);
  margin-right: 6px;
}
.task__line--cursor {
  color: var(--np-code-dim);
  animation: blink 1s step-end infinite;
}
@keyframes blink {
  50% {
    opacity: 0;
  }
}
.task__next {
  margin-top: 10px;
  display: flex;
  gap: 6px;
  align-items: flex-start;
  padding: 8px 10px;
  border-radius: 8px;
  background: var(--np-warning-weak);
  color: var(--np-warning-text);
  font-size: var(--np-fs-sm);
}

/* 交互：任务行悬停，日志区滚动条统一 */
.task {
  transition: background-color var(--np-duration-fast) var(--np-ease);
  border-radius: var(--np-radius-sm);
}
.task:hover {
  background: var(--np-fill-a);
}
.task__log {
  scrollbar-width: thin;
}

</style>
