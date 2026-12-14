import { createApp } from 'vue'
import ArcoVue from '@arco-design/web-vue'
import '@arco-design/web-vue/dist/arco.css'
import App from './App.vue'
import { initTheme } from './composables/useTheme'
import './styles/index.css'

initTheme()

const app = createApp(App)
app.use(ArcoVue)
app.mount('#app')