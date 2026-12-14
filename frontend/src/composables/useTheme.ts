import { ref } from 'vue'

export type Theme = 'light' | 'dark'

// 与 index.html 的首屏恢复脚本共用同一个存储键
const STORAGE_KEY = 'theme'

/** 当前是否为暗色主题，默认暗色 */
export const isDark = ref(true)

/**
 * 应用主题。
 * Arco Design 的暗色模式约定：暗色时给 body 设置 arco-theme="dark"，亮色时移除该属性。
 */
function applyTheme(theme: Theme) {
  if (theme === 'dark') {
    document.body.setAttribute('arco-theme', 'dark')
  } else {
    document.body.removeAttribute('arco-theme')
  }
  isDark.value = theme === 'dark'
}

/** 在应用挂载前调用，恢复用户上次选择的主题 */
export function initTheme() {
  let saved: string | null = null
  try {
    saved = localStorage.getItem(STORAGE_KEY)
  } catch {
    // 浏览器禁用本地存储时使用默认主题
  }
  applyTheme(saved === 'light' ? 'light' : 'dark')
}

/** 在亮色 / 暗色之间切换，并记住用户选择 */
export function toggleTheme() {
  const next: Theme = isDark.value ? 'light' : 'dark'
  applyTheme(next)
  try {
    localStorage.setItem(STORAGE_KEY, next)
  } catch {
    // 存储不可用时仅本次会话生效
  }
}
