import { initChoices } from './choices.js'
import { initReader } from './reader.js'
import { initSearch } from './search.js'
const data = JSON.parse(document.getElementById('kd-data').textContent)
data.index = (window.__KD_INDEX || []).map((row) => ({ ...row, url: data.site.base + row.url }))
initChoices(data)
initReader(data)
initSearch(data)
