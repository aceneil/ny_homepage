<!--
  页脚（取自 ffneil SiteFooter）
  ============
  - 顶部分割线
  - 线下居中：logo + Powered by Neil Stem Lab + build 版本戳
  - 高度、logo、字号、间距跟随视口等比缩放
  - sticky 底部：内容较长时始终贴底，滚到文档底回到自身位置
-->
<template>
  <footer class="app-footer" aria-label="页脚">
    <div class="app-footer__inner">
      <img class="app-footer__logo" src="/neil-lab-logo.png?v=1" alt="Neil Stem Lab" />
      <span class="app-footer__text">Powered by Neil Stem Lab</span>
      <span class="app-footer__build" :title="`build ${buildId}`">build {{ buildShort }}</span>
    </div>
  </footer>
</template>

<script setup lang="ts">
/**
 * build 版本戳：部署后可直接看出浏览器拿到的是新 build 还是旧 build。
 * 显示到分钟：'2026-11-23T10:09:12.345Z' → '2026-11-23 10:09'
 */
const buildId = __BUILD_ID__
const buildShort = buildId.replace('T', ' ').slice(0, 16)
</script>

<style scoped>
.app-footer {
  /* 与 ffneil 页脚一致的流体比例：1920 视口下高度约 64px、logo 约 24px */
  --footer-height: clamp(56px, 0.8333vw + 48px, 80px);
  --footer-font: calc(var(--footer-height) * 0.195);
  --footer-pad-y: calc(var(--footer-height) * 0.203);
  --footer-pad-x: calc(var(--footer-height) * 0.313);

  position: sticky;
  bottom: 0;
  z-index: 40;
  width: 100%;
  margin-top: auto;
  /* 分隔线用内阴影画在框内，保证页脚总高精确等于 --footer-height */
  background: var(--bg-base);
  box-shadow: inset 0 1px 0 var(--border-color);
  transition: background-color var(--transition-fast);
}

.app-footer__inner {
  box-sizing: border-box;
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: center;
  gap: calc(var(--footer-height) * 0.138);
  min-height: var(--footer-height);
  padding: var(--footer-pad-y) var(--footer-pad-x);
  font-family: var(--font-sans);
  font-size: var(--footer-font);
  line-height: 1.2;
}

.app-footer__logo {
  display: block;
  height: calc(var(--footer-height) * 0.37);
  width: auto;
}

.app-footer__text {
  letter-spacing: 0.2px;
  color: var(--text-secondary);
}

.app-footer__build {
  font-size: calc(var(--footer-font) * 0.85);
  letter-spacing: 0.2px;
  color: var(--text-muted);
  font-variant-numeric: tabular-nums;
  opacity: 0.85;
}
</style>
