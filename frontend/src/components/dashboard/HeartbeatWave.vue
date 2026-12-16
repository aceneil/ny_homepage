<script setup lang="ts">
import { computed, useId } from 'vue'

const props = withDefaults(defineProps<{
  /** 心跳是否正常：正常显示红色爱心 + 动态心电波形；异常显示橙色爱心 + 平线 + 感叹号 */
  ok: boolean
  /** 无障碍标签 */
  label?: string
  /** 原生 title 提示 */
  title?: string
}>(), {
  label: '',
  title: '',
})

const HEART_PATH = `M110,64
  C98,42 66,38 44,60
  C22,82 28,122 110,190
  C192,122 198,82 176,60
  C154,38 122,42 110,64 Z`

// 正常心电波形与死亡等电位平直线（坐标基于 220x220 viewBox）
const NORMAL_POINTS = '28,108 82,108 98,60 113,154 127,86 137,108 192,108'
const FLAT_POINTS = '28,108 192,108'

const ariaLabel = computed(() => props.label || (props.ok ? '心跳正常' : '心跳异常'))
const hint = computed(() => props.title || (props.ok ? '心跳：正常' : '心跳：异常'))
const revealClipId = `heartbeat-reveal-${useId()}`
</script>

<template>
  <span
    class="heartbeat-heart"
    :class="ok ? 'heartbeat-heart--ok' : 'heartbeat-heart--error'"
    role="img"
    :aria-label="ariaLabel"
    :title="hint"
  >
    <svg class="heartbeat-heart__svg" viewBox="0 0 220 220" aria-hidden="true">
      <defs>
        <clipPath :id="revealClipId">
          <rect
            class="heartbeat-heart__reveal"
            :class="ok ? 'heartbeat-heart__reveal--normal' : 'heartbeat-heart__reveal--flat'"
            x="0"
            y="0"
            width="220"
            height="220"
          />
        </clipPath>
      </defs>

      <template v-if="ok">
        <path class="heartbeat-heart__pulse" :d="HEART_PATH" />
        <path class="heartbeat-heart__pulse heartbeat-heart__pulse--delay" :d="HEART_PATH" />
      </template>

      <path
        class="heartbeat-heart__shape"
        :class="{ 'heartbeat-heart__shape--dead': !ok }"
        :d="HEART_PATH"
      />

      <polyline
        class="heartbeat-heart__ecg"
        :clip-path="`url(#${revealClipId})`"
        :points="ok ? NORMAL_POINTS : FLAT_POINTS"
      />

      <g v-if="!ok" class="heartbeat-heart__flat-head-track">
        <circle class="heartbeat-heart__flat-head" cx="28" cy="108" r="10" />
      </g>

      <g v-if="!ok" class="heartbeat-heart__warn">
        <rect x="180" y="18" width="12" height="28" rx="6" />
        <circle cx="186" cy="56" r="6.5" />
      </g>
    </svg>
  </span>
</template>

<style scoped>
.heartbeat-heart {
  --heart-red: #dc2027;
  --heart-dead: #ff7a00;

  flex: none;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 34px;
  height: 34px;
  margin-left: 2px;
}

.heartbeat-heart__svg {
  display: block;
  width: 100%;
  height: 100%;
  overflow: visible;
}

/* 正常状态外圈心跳：与 2.4s 心电线周期同步，双圈错峰外扩 */
.heartbeat-heart__pulse {
  fill: none;
  stroke: var(--heart-red);
  stroke-width: 1.2px;
  stroke-linecap: round;
  stroke-linejoin: round;
  vector-effect: non-scaling-stroke;
  transform-box: fill-box;
  transform-origin: center;
  opacity: 0;
  pointer-events: none;
  animation: heartbeat-ring 2.4s ease-out infinite;
}

.heartbeat-heart__pulse--delay {
  animation-delay: 1.2s;
}

.heartbeat-heart__shape {
  fill: var(--heart-red);
  transition: fill 0.25s ease;
}

.heartbeat-heart__shape--dead {
  fill: var(--heart-dead);
}

.heartbeat-heart__ecg {
  fill: none;
  stroke: var(--dash-panel);
  stroke-width: 1.6px;
  stroke-linecap: round;
  stroke-linejoin: round;
  vector-effect: non-scaling-stroke;
}

/* 用 clipPath 从左向右揭示折线，确保明确的左→右绘制方向 */
.heartbeat-heart__reveal {
  transform-box: fill-box;
  transform-origin: left center;
  transform: scaleX(0);
}

.heartbeat-heart__reveal--normal {
  animation: heartbeat-ecg-reveal-normal 2.4s linear infinite;
}

.heartbeat-heart__reveal--flat {
  animation: heartbeat-ecg-reveal-flat 2.4s linear infinite;
}

/* 死亡平线头部的白色闪动小圆点：与平线绘制同步，到达右心缘后消失 */
.heartbeat-heart__flat-head-track {
  opacity: 0;
  pointer-events: none;
  animation: heartbeat-flat-head-move 2.4s linear infinite;
}

.heartbeat-heart__flat-head {
  fill: #ffffff;
  animation: heartbeat-flat-head-blink 0.2s ease-in-out infinite alternate;
}

.heartbeat-heart__warn {
  fill: var(--heart-dead);
  transform-box: fill-box;
  transform-origin: center;
  animation: heartbeat-warn 0.8s ease-in-out infinite alternate;
}

@keyframes heartbeat-ring {
  0% {
    transform: scale(1);
    opacity: 0.65;
  }
  100% {
    transform: scale(1.5);
    opacity: 0;
  }
}

@keyframes heartbeat-ecg-reveal-normal {
  0% {
    transform: scaleX(0);
  }
  68% {
    transform: scaleX(1);
  }
  100% {
    transform: scaleX(1);
  }
}

@keyframes heartbeat-ecg-reveal-flat {
  0% {
    transform: scaleX(0);
  }
  68% {
    transform: scaleX(1);
  }
  100% {
    transform: scaleX(1);
  }
}

@keyframes heartbeat-flat-head-move {
  0%,
  8.65% {
    transform: translateX(0);
    opacity: 0;
  }
  8.66% {
    opacity: 1;
  }
  59.3% {
    transform: translateX(164px);
    opacity: 1;
  }
  59.4%,
  100% {
    transform: translateX(164px);
    opacity: 0;
  }
}

@keyframes heartbeat-flat-head-blink {
  from {
    opacity: 0.15;
  }
  to {
    opacity: 0.55;
  }
}

@keyframes heartbeat-warn {
  from {
    transform: scale(1);
  }
  to {
    transform: scale(1.08);
  }
}

@media (max-width: 500px) {
  .heartbeat-heart {
    width: 28px;
    height: 28px;
    margin-left: 1px;
  }
}

@media (prefers-reduced-motion: reduce) {
  .heartbeat-heart__pulse,
  .heartbeat-heart__reveal--normal,
  .heartbeat-heart__reveal--flat,
  .heartbeat-heart__flat-head-track,
  .heartbeat-heart__flat-head,
  .heartbeat-heart__warn {
    animation: none;
  }

  .heartbeat-heart__pulse,
  .heartbeat-heart__flat-head-track {
    opacity: 0;
  }

  .heartbeat-heart__reveal--normal,
  .heartbeat-heart__reveal--flat {
    transform: scaleX(1);
  }
}
</style>
