<script setup lang="ts">
import { computed } from 'vue'

const props = withDefaults(
  defineProps<{
    points: number[]
    color?: string
    width?: number
    height?: number
  }>(),
  { color: '#3b82f6', width: 120, height: 34 },
)

const id = Math.random().toString(36).slice(2, 8)

const geom = computed(() => {
  const pts = props.points.length ? props.points : [0, 0]
  const max = Math.max(...pts)
  const min = Math.min(...pts)
  const span = max - min || 1
  const stepX = 100 / Math.max(pts.length - 1, 1)
  const coords = pts.map((p, i) => {
    const x = i * stepX
    const y = 28 - ((p - min) / span) * 24
    return `${x.toFixed(2)},${y.toFixed(2)}`
  })
  return {
    line: coords.join(' '),
    area: `M0,30 L${coords.join(' L')} L100,30 Z`,
  }
})
</script>

<template>
  <svg :width="width" :height="height" viewBox="0 0 100 30" preserveAspectRatio="none" class="spark">
    <defs>
      <linearGradient :id="`g-${id}`" x1="0" y1="0" x2="0" y2="1">
        <stop offset="0%" :stop-color="color" stop-opacity="0.35" />
        <stop offset="100%" :stop-color="color" stop-opacity="0" />
      </linearGradient>
    </defs>
    <path :d="geom.area" :fill="`url(#g-${id})`" />
    <polyline
      :points="geom.line"
      fill="none"
      :stroke="color"
      stroke-width="1.4"
      stroke-linecap="round"
      stroke-linejoin="round"
      vector-effect="non-scaling-stroke"
    />
  </svg>
</template>

<style scoped>
.spark {
  display: block;
  overflow: visible;
}
</style>
