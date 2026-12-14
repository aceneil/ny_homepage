<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import type { IconTone } from '@/types'

const props = withDefaults(defineProps<{
  /** 'home' 显示房屋图标；其余先尝试 /data/icon 中同名图标，失败时显示字母缩写 */
  icon?: string
  tone?: IconTone
  name?: string
}>(), {
  icon: '',
  tone: 'slate',
  name: '',
})

const imageFailed = ref(false)

watch(
  () => props.icon,
  () => {
    imageFailed.value = false
  },
)

const isHome = computed(() => props.icon === 'home')
const showImage = computed(() => !isHome.value && Boolean(props.icon) && !imageFailed.value)
const imageUrl = computed(() => `/api/icons/${encodeURIComponent(props.icon ?? '')}`)

const label = computed(() => {
  if (props.icon && props.icon !== 'home') return props.icon.slice(0, 2)
  const parts = props.name.split(/\s+/).filter(Boolean)
  if (parts.length === 0) return '?'
  if (parts.length === 1) return parts[0].slice(0, 2).toUpperCase()
  return parts.slice(0, 2).map((part) => part[0]).join('').toUpperCase()
})
</script>

<template>
  <span
    class="icon-badge"
    :class="[`icon-badge--${tone}`, { 'icon-badge--compact': label.length >= 3 && !isHome, 'icon-badge--image': showImage }]"
    aria-hidden="true"
  >
    <img
      v-if="showImage"
      class="icon-badge__img"
      :src="imageUrl"
      alt=""
      @error="imageFailed = true"
    />
    <svg
      v-else-if="isHome"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      stroke-width="1.9"
      stroke-linecap="round"
      stroke-linejoin="round"
    >
      <path d="M3 10.5 12 3l9 7.5" />
      <path d="M5.5 9.5V21h13V9.5" />
      <path d="M9.5 21v-6h5v6" />
    </svg>
    <template v-else>{{ label }}</template>
  </span>
</template>

<style scoped>
.icon-badge {
  flex: none;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 36px;
  height: 36px;
  border-radius: 10px;
  color: #f8fafc;
  font-family: var(--font-mono);
  font-size: 13px;
  font-weight: 700;
  line-height: 1;
  letter-spacing: -0.03em;
  user-select: none;
  box-shadow:
    inset 0 0 0 1px rgba(255, 255, 255, 0.14),
    0 4px 10px rgba(0, 0, 0, 0.14);
}

.icon-badge svg {
  display: block;
  width: 19px;
  height: 19px;
}

.icon-badge--image {
  overflow: hidden;
  background: var(--dash-panel);
  box-shadow:
    inset 0 0 0 1px var(--dash-border),
    0 4px 10px rgba(0, 0, 0, 0.14);
}

.icon-badge__img {
  display: block;
  width: 100%;
  height: 100%;
  object-fit: cover;
}

.icon-badge--compact {
  font-size: 10px;
  letter-spacing: 0;
}

.icon-badge--teal {
  background: linear-gradient(135deg, #0f5f5a, #0d9488);
  color: #ccfbf1;
}

.icon-badge--blue {
  background: linear-gradient(135deg, #1e3a8a, #2563eb);
  color: #dbeafe;
}

.icon-badge--purple {
  background: linear-gradient(135deg, #4c1d95, #7c3aed);
  color: #ede9fe;
}

.icon-badge--amber {
  background: linear-gradient(135deg, #78350f, #d97706);
  color: #fef3c7;
}

.icon-badge--rose {
  background: linear-gradient(135deg, #881337, #e11d48);
  color: #ffe4e6;
}

.icon-badge--cyan {
  background: linear-gradient(135deg, #155e75, #0891b2);
  color: #cffafe;
}

.icon-badge--green {
  background: linear-gradient(135deg, #14532d, #16a34a);
  color: #dcfce7;
}

.icon-badge--indigo {
  background: linear-gradient(135deg, #312e81, #4f46e5);
  color: #e0e7ff;
}

.icon-badge--slate {
  background: linear-gradient(135deg, #334155, #475569);
  color: #f1f5f9;
}

@media (max-width: 420px) {
  .icon-badge {
    width: 32px;
    height: 32px;
    border-radius: 9px;
    font-size: 11px;
  }

  .icon-badge svg {
    width: 17px;
    height: 17px;
  }

  .icon-badge--compact {
    font-size: 8.5px;
  }
}
</style>