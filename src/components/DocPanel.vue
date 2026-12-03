<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { marked } from 'marked'
import DOMPurify from 'dompurify'
import { DOCS, GENERIC_DOC } from '@/data/mock'

const props = defineProps<{ appKey: string }>()

/** 应用 → 相关专题；影音那几个顺手把命名/硬解带上，省得再去别处找 */
const TOPIC_MAP: Record<string, string[]> = {
  jellyfin: ['naming', 'hwdecode'],
  emby: ['naming', 'hwdecode'],
  moviepilot: ['naming', 'hwdecode'],
  qbittorrent: ['naming'],
}

const TOPIC_TITLE: Record<string, string> = {
  naming: '媒体库怎么命名',
  hwdecode: '硬解怎么开',
  frp: '内网穿透怎么做',
}

const active = ref(props.appKey)
watch(
  () => props.appKey,
  (v) => {
    active.value = v
  },
)

const topics = computed(() => TOPIC_MAP[props.appKey] ?? [])
const html = computed(() =>
  DOMPurify.sanitize(marked.parse(DOCS[active.value] ?? GENERIC_DOC) as string),
)
</script>

<template>
  <div class="doc">
    <div v-if="topics.length" class="doc__chips">
      <button class="chip" :class="{ 'is-active': active === appKey }" @click="active = appKey">
        本应用
      </button>
      <button
        v-for="t in topics"
        :key="t"
        class="chip"
        :class="{ 'is-active': active === t }"
        @click="active = t"
      >
        {{ TOPIC_TITLE[t] }}
      </button>
    </div>
    <div class="prose" v-html="html" />
  </div>
</template>

<style scoped>
.doc__chips {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  margin-bottom: 14px;
}
.chip {
  height: 26px;
  padding: 0 10px;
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

.prose :deep(h2) {
  font-size: var(--np-fs-lg);
  font-weight: 600;
  margin: 20px 0 8px;
  color: var(--np-text);
}
.prose :deep(h2:first-child) {
  margin-top: 0;
}
.prose :deep(p) {
  font-size: var(--np-fs-md);
  line-height: 1.85;
  color: var(--np-text-2);
  margin: 8px 0;
}
.prose :deep(ul),
.prose :deep(ol) {
  padding-left: 20px;
  margin: 8px 0;
}
.prose :deep(li) {
  font-size: var(--np-fs-md);
  line-height: 1.85;
  color: var(--np-text-2);
}
.prose :deep(code) {
  background: var(--np-fill-b);
  padding: 1px 5px;
  border-radius: 4px;
  font-size: var(--np-fs-sm);
  font-family: 'Cascadia Mono', Consolas, monospace;
  color: var(--np-primary-text);
}
.prose :deep(pre) {
  background: var(--np-fill-a);
  border: 1px solid var(--np-line);
  border-radius: 8px;
  padding: 10px 12px;
  overflow-x: auto;
}
.prose :deep(pre code) {
  background: transparent;
  padding: 0;
  color: var(--np-text-2);
}
.prose :deep(strong) {
  color: var(--np-text);
  font-weight: 600;
}
.prose :deep(blockquote) {
  margin: 10px 0;
  padding: 8px 12px;
  border-left: 3px solid var(--np-primary-line);
  background: var(--np-primary-weak);
  border-radius: 0 8px 8px 0;
}
</style>
