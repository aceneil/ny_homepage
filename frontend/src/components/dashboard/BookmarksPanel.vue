<script setup lang="ts">
import type { StatusItemData } from '@/types'
import DashboardSection from './DashboardSection.vue'
import StatusItem from './StatusItem.vue'

defineProps<{
  items: StatusItemData[]
}>()
</script>

<template>
  <DashboardSection title="BOOKMARKS">
    <div v-if="items.length" class="status-grid">
      <StatusItem v-for="item in items" :key="item.id" :item="item" />
    </div>
    <div v-else class="dash-empty">暂无书签数据</div>
  </DashboardSection>
</template>
