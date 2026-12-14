<template>
  <footer class="app-footer" aria-label="页脚预留区域">
    <div class="app-footer__inner">
      <span class="app-footer__label">FOOTER</span>
      <span class="app-footer__text">页脚预留区域</span>
    </div>
  </footer>
</template>

<style scoped>
.app-footer {
  width: 100%;
  margin-top: auto;
}

.app-footer__inner {
  box-sizing: border-box;
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 10px;
  width: 100%;
  max-width: calc(var(--page-max-width) + var(--page-gutter) * 2);
  min-height: 92px;
  margin: 0 auto;
  padding: 24px var(--page-gutter) 28px;
  border-top: 1px solid var(--dash-divider);
  font-family: var(--font-mono);
  font-size: 11px;
  letter-spacing: 0.08em;
  color: var(--dash-muted);
}

.app-footer__label {
  color: var(--dash-title);
}

.app-footer__text {
  opacity: 0.8;
}
</style>
