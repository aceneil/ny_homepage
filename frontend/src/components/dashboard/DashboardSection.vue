<script setup lang="ts">
defineProps<{
  title: string
}>()
</script>

<template>
  <section class="dash-section">
    <header class="dash-section__header">
      <h2 class="dash-section__title">{{ title }}</h2>
      <span class="dash-section__line" aria-hidden="true" />
      <div v-if="$slots.extra" class="dash-section__extra">
        <slot name="extra" />
      </div>
    </header>
    <slot />
  </section>
</template>
