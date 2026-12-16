/// <reference types="vite/client" />

declare module '*.vue' {
  import type { DefineComponent } from 'vue'
  const component: DefineComponent<{}, {}, any>
  export default component
}

/** 编译时刻（UTC ISO）—— vite define 注入，用于页脚显示 build 版本 */
declare const __BUILD_ID__: string