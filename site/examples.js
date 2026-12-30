// Same renderers and localized, precompiled examples as the user guide.
import { initApiDemo } from './api-demo.js'
import { initComponents } from './components.js'

initComponents()
initApiDemo({ site: { lang: document.documentElement.lang } })
