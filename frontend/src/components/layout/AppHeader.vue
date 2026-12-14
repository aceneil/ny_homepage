<script setup lang="ts">
import { computed } from 'vue'
import { IconMoonFill, IconSunFill } from '@arco-design/web-vue/es/icon'
import { isDark, toggleTheme } from '@/composables/useTheme'
import type { HeaderResourceItem } from '@/types'
import HeaderResource from './HeaderResource.vue'

defineProps<{
  resources: HeaderResourceItem[]
}>()

const themeLabel = computed(() => (isDark.value ? '切换到亮色模式' : '切换到暗黑模式'))
const themeIcon = computed(() => (isDark.value ? IconSunFill : IconMoonFill))
</script>

<template>
  <header class="app-header">
    <div class="app-header__inner">
      <div class="app-header__resources" role="group" aria-label="系统资源状态">
        <HeaderResource
          v-for="item in resources"
          :key="item.kind"
          :name="item.name"
          :value="item.value"
          :label="item.label"
          :percent="item.percent"
          :tooltip="item.tooltip"
        >
          <template #icon>
            <!-- CPU -->
            <svg
              v-if="item.kind === 'cpu'"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              stroke-width="1.8"
              stroke-linecap="round"
              stroke-linejoin="round"
              aria-hidden="true"
            >
              <rect x="6" y="6" width="12" height="12" rx="2.5" />
              <rect x="9.5" y="9.5" width="5" height="5" rx="1" />
              <path d="M9 3v3M15 3v3M9 18v3M15 18v3M3 9h3M3 15h3M18 9h3M18 15h3" />
            </svg>

            <!-- 内存 -->
            <svg
              v-else-if="item.kind === 'memory'"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              stroke-width="1.8"
              stroke-linecap="round"
              stroke-linejoin="round"
              aria-hidden="true"
            >
              <rect x="2.5" y="7" width="19" height="9" rx="2" />
              <path d="M6.5 10.25v2.5M10 10.25v2.5M14 10.25v2.5M17.5 10.25v2.5" />
              <path d="M6.5 16v2.5M10 16v2.5M14 16v2.5M17.5 16v2.5" />
            </svg>

            <!-- 磁盘 -->
            <svg
              v-else
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              stroke-width="1.8"
              stroke-linecap="round"
              stroke-linejoin="round"
              aria-hidden="true"
            >
              <rect x="3" y="4" width="18" height="16" rx="3" />
              <path d="M3 14h18" />
              <circle cx="7" cy="17" r="1" fill="currentColor" stroke="none" />
              <path d="M11 17h6" />
            </svg>
          </template>
        </HeaderResource>
      </div>

      <div class="app-header__actions">
        <a-tooltip :content="themeLabel" position="bottom">
          <a-button
            class="theme-toggle"
            shape="circle"
            :aria-label="themeLabel"
            @click="toggleTheme"
          >
            <Transition name="theme-icon" mode="out-in">
              <span :key="isDark ? 'sun' : 'moon'" class="theme-toggle__icon">
                <component :is="themeIcon" />
              </span>
            </Transition>
          </a-button>
        </a-tooltip>
      </div>
    </div>
  </header>
</template>

<style scoped>
.app-header {
  position: sticky;
  top: 0;
  z-index: 100;
  background: var(--header-bg);
  border-bottom: 1px solid var(--header-border);
  -webkit-backdrop-filter: blur(20px) saturate(140%);
  backdrop-filter: blur(20px) saturate(140%);
  transition: background-color var(--transition-fast), border-color var(--transition-fast);
}

.app-header__inner {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 24px;
  box-sizing: border-box;
  width: 100%;
  max-width: calc(var(--page-max-width) + var(--page-gutter) * 2);
  min-height: var(--header-height);
  margin: 0 auto;
  padding: 0 var(--page-gutter);
}

.app-header__resources {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 16px;
  flex: 0 1 500px;
  min-width: 0;
}

.app-header__actions {
  display: flex;
  align-items: center;
  gap: 8px;
  flex: none;
}

.theme-toggle.arco-btn {
  width: 40px;
  height: 40px;
  padding: 0;
  color: var(--header-icon);
  background: var(--header-control-bg);
  border: 1px solid var(--header-control-border);
  box-shadow: none;
  transition:
    color var(--transition-fast),
    background-color var(--transition-fast),
    border-color var(--transition-fast),
    transform var(--transition-fast);
}

.theme-toggle.arco-btn:hover {
  color: var(--header-value);
  background: var(--header-control-bg-hover);
  border-color: var(--header-control-border-hover);
}

.theme-toggle.arco-btn:active {
  transform: scale(0.94);
}

.theme-toggle.arco-btn:focus-visible {
  outline: 2px solid var(--brand-color);
  outline-offset: 2px;
}

.theme-toggle__icon {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  font-size: 18px;
  line-height: 1;
}

.theme-icon-enter-active,
.theme-icon-leave-active {
  transition: opacity 0.18s ease, transform 0.18s ease;
}

.theme-icon-enter-from {
  opacity: 0;
  transform: rotate(-45deg) scale(0.7);
}

.theme-icon-leave-to {
  opacity: 0;
  transform: rotate(45deg) scale(0.7);
}

@media (max-width: 720px) {
  .app-header__inner {
    gap: 12px;
    min-height: 60px;
  }

  .app-header__resources {
    gap: 10px;
  }

  .theme-toggle.arco-btn {
    width: 36px;
    height: 36px;
  }
}

@media (max-width: 500px) {
  .app-header__inner {
    gap: 10px;
  }

  .app-header__resources {
    gap: 8px;
  }
}

@media (prefers-reduced-motion: reduce) {
  .theme-toggle.arco-btn,
  .theme-toggle__icon,
  .theme-icon-enter-active,
  .theme-icon-leave-active {
    transition: none;
  }
}
</style>
