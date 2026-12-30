import { localize } from './i18n.js'

// The figure and source switch work without JS. Only the enlarged view
// needs client state. Clone the static SVG, never interpret its source.
export function initDiagrams(data) {
  if (typeof HTMLDialogElement === 'undefined') return
  const t = localize(data.site.lang)
  function create(tag, parent, cls = '') {
    const node = document.createElement(tag)
    if (cls) node.className = cls
    parent.append(node)
    return node
  }
  const dialog = create('dialog', document.body, 'kd-canvas-dialog')
  const header = create('header', dialog)
  const title = create('strong', header)
  const view = create('div', dialog, 'md-viewport')
  view.tabIndex = 0
  let zoom = 1,
    fitMode = true,
    drag
  function control(label, glyph, action) {
    const btn = create('button', header)
    btn.type = 'button'
    btn.title = label
    btn.setAttribute('aria-label', label)
    btn.textContent = glyph
    btn.addEventListener('click', action)
    return btn
  }
  const less = control(t('축소', 'Zoom out', '縮小'), '−', () => resize(zoom / 1.25))
  const status = create('output', header)
  const more = control(t('확대', 'Zoom in', '拡大'), '+', () => resize(zoom * 1.25))
  control(t('화면에 맞추기', 'Fit to window', 'ウィンドウに合わせる'), t('맞춤', 'Fit', '全体表示'), () =>
    resize(),
  )
  const close = control(t('닫기', 'Close', '閉じる'), '×', () => dialog.close())
  close.autofocus = true
  function resize(next) {
    const svg = view.firstElementChild
    if (!svg || !dialog.open) return
    const { width, height } = svg.viewBox.baseVal
    const fit = Math.min(view.clientWidth / width, view.clientHeight / height, 1.5)
    const min = Math.min(fit, 0.2)
    const cx = (view.scrollLeft + view.clientWidth / 2) / view.scrollWidth
    const cy = (view.scrollTop + view.clientHeight / 2) / view.scrollHeight
    fitMode = next === undefined
    zoom = Math.max(min, Math.min(next ?? fit, 4))
    svg.style.setProperty('--md-zoom', width * zoom + 'px')
    status.textContent = Math.round(zoom * 100) + '%'
    less.disabled = zoom <= min
    more.disabled = zoom >= 4
    view.scrollLeft = cx * view.scrollWidth - view.clientWidth / 2
    view.scrollTop = cy * view.scrollHeight - view.clientHeight / 2
  }
  for (const btn of document.querySelectorAll('[data-diagram-expand]')) {
    btn.hidden = false
    btn.addEventListener('click', () => {
      const svg = btn.closest('figure').querySelector('.md-svg')
      title.textContent = svg.getAttribute('aria-label')
      dialog.setAttribute('aria-label', title.textContent)
      view.replaceChildren(svg.cloneNode(true))
      dialog.showModal()
      resize()
    })
  }
  dialog.addEventListener('close', () => {
    if (dialog.open) return
    view.replaceChildren()
    drag = null
  })
  dialog.addEventListener('click', (event) => {
    if (event.target !== dialog) return
    const r = dialog.getBoundingClientRect()
    if (
      event.clientX < r.left ||
      event.clientX > r.right ||
      event.clientY < r.top ||
      event.clientY > r.bottom
    )
      dialog.close()
  })
  dialog.addEventListener('keydown', (event) => {
    if (event.altKey || event.ctrlKey || event.metaKey) return
    if (event.key === '+' || event.key === '=') resize(zoom * 1.25)
    else if (event.key === '-') resize(zoom / 1.25)
    else if (event.key === '0') resize()
    else return
    event.preventDefault()
  })
  window.addEventListener('resize', () => {
    if (fitMode && dialog.open) resize()
  })
  view.addEventListener('pointerdown', (e) => {
    if (e.button !== 0 || e.pointerType !== 'mouse') return
    drag = { x: view.scrollLeft + e.clientX, y: view.scrollTop + e.clientY, id: e.pointerId }
    view.setPointerCapture(e.pointerId)
  })
  view.addEventListener('pointermove', (e) => {
    if (drag?.id !== e.pointerId) return
    view.scrollTo(drag.x - e.clientX, drag.y - e.clientY)
  })
  view.addEventListener('lostpointercapture', () => {
    drag = null
  })
}
