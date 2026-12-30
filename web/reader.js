import { localize } from './i18n.js'
import { initNavigation } from './navigation.js'

// Progressive enhancement. Navigation, anchors, code and prose are in the HTML.
import { enhanceCode } from './code.js'

const $ = (selector, root = document) => root.querySelector(selector)
const all = (selector, root = document) => [...root.querySelectorAll(selector)]
const root = document.documentElement
const allowMotion = matchMedia('screen and (prefers-reduced-motion: no-preference)')
const svg = 'http://www.w3.org/2000/svg'

function element(tag, className, text) {
  const el = document.createElement(tag)
  if (className) el.className = className
  if (text) el.textContent = text
  return el
}

function icon(name) {
  const box = document.createElementNS(svg, 'svg')
  box.setAttribute('class', 'kd-icon')
  box.setAttribute('aria-hidden', 'true')
  box.setAttribute('width', '18')
  box.setAttribute('height', '18')
  const use = document.createElementNS(svg, 'use')
  use.setAttribute('href', '#kd-icon-' + name)
  box.append(use)
  return box
}

function button(glyph, title, action) {
  const btn = element('button', 'kd-icon-btn')
  btn.type = 'button'
  btn.title = title
  btn.setAttribute('aria-label', title)
  btn.append(icon(glyph))
  if (action) btn.addEventListener('click', action)
  return btn
}

function storage(key, value) {
  try {
    if (value === undefined) return localStorage.getItem(key)
    localStorage.setItem(key, value)
    return true
  } catch {
    return false
  }
}

function closeTools() {
  const tools = $('.kd-tools')
  if (!tools.open) return
  tools.open = false
  $('summary', tools).focus({ preventScroll: true })
}

function initMenus() {
  const media = matchMedia('(prefers-color-scheme: dark)')
  const key = 'tora:theme'
  let mode = storage(key)
  const resolvedTheme = () => (mode === 'system' ? (media.matches ? 'dark' : 'light') : mode)
  function apply() {
    if (!['light', 'dark'].includes(mode)) mode = 'system'
    root.dataset.theme = resolvedTheme()
    for (const option of all('.kd-theme [data-mode]')) {
      option.setAttribute('aria-pressed', String(option.dataset.mode === mode))
    }
  }
  for (const option of all('.kd-theme [data-mode]')) {
    option.addEventListener('click', () => {
      mode = option.dataset.mode
      storage(key, mode)
      closeTools()
      // Only crossfade an intentional palette change. First paint and OS
      // changes should never capture the document or delay the reader.
      if (allowMotion.matches && document.startViewTransition && resolvedTheme() !== root.dataset.theme) {
        document.startViewTransition(apply)
      } else apply()
    })
  }
  apply()
  media.addEventListener('change', apply)
  window.addEventListener('storage', (event) => {
    if (event.key === key) {
      mode = event.newValue
      apply()
    }
  })
  const dismiss = (event) => {
    for (const menu of all('.kd-pop[open]')) {
      if (!menu.contains(event.target)) menu.open = false
    }
  }
  document.addEventListener('kd:close-menus', () => {
    for (const menu of all('.kd-pop[open]')) menu.open = false
  })
  document.addEventListener('click', dismiss)
  document.addEventListener('focusin', dismiss)
  document.addEventListener('keydown', (event) => {
    const menu = $('.kd-pop[open]')
    if (menu && event.key === 'Escape' && !event.isComposing) {
      menu.open = false
      $('summary', menu).focus({ preventScroll: true })
    }
  })
  if (!/Mac|iPhone|iPad/.test(navigator.platform)) $('.kd-search kbd').textContent = 'Ctrl K'
}

// Move (rather than duplicate) an existing navigation or code block into
// a native dialog. Native close restores focus, including on Escape.
function createDialog() {
  const dialog = $('.kd-dialog')
  const body = $('.kd-dialog-body', dialog)
  let restore = null
  let leaving = null
  function finish() {
    leaving?.cancel()
    leaving = null
    if (!restore) return
    restore()
    restore = null
    body.replaceChildren()
  }
  function closeNow() {
    dialog.close()
    finish()
  }
  function close() {
    if (leaving || !dialog.open) return
    if (!allowMotion.matches || !dialog.animate) return closeNow()
    const shift = dialog.dataset.view === 'rail' ? '-16px 0' : '0 5px'
    leaving = dialog.animate({ opacity: 0, translate: shift }, { duration: 115, easing: 'ease-in' })
    leaving.onfinish = closeNow
  }
  function show(view, title, content, onClose) {
    if (dialog.open) closeNow()
    finish()
    const placeholder = element('div')
    const moved = content.isConnected
    if (moved) {
      // Removing a tall code example would clamp the underlying page's
      // scroll position to its new (shorter) document height.
      if (view === 'rail') placeholder.hidden = true
      if (view === 'code') {
        placeholder.style.height = content.offsetHeight + 'px'
        placeholder.style.marginBlock = getComputedStyle(content).marginBlock
      }
      content.replaceWith(placeholder)
    }
    restore = () => {
      if (moved) placeholder.replaceWith(content)
      onClose?.()
    }
    dialog.dataset.view = view
    $('#kd-dialog-title', dialog).textContent = title
    body.replaceChildren(content)
    dialog.showModal()
    dialog.scrollTop = 0
  }
  $('[data-close]', dialog).addEventListener('click', close)
  dialog.addEventListener('cancel', (event) => {
    event.preventDefault()
    close()
  })
  dialog.addEventListener('close', () => {
    if (!dialog.open) finish()
  })
  dialog.addEventListener('click', (event) => {
    if (event.target.closest('a')) return closeNow()
    if (event.target !== dialog) return
    const rect = dialog.getBoundingClientRect()
    if (
      event.clientX < rect.left ||
      event.clientX > rect.right ||
      event.clientY < rect.top ||
      event.clientY > rect.bottom
    )
      close()
  })
  for (const opener of all('[data-drawer]')) {
    const view = opener.dataset.drawer
    const nav = $('.kd-' + view)
    opener.addEventListener('click', () => {
      show(view, nav.getAttribute('aria-label'), nav)
      const active = $('[aria-current]', nav)
      if (active) active.scrollIntoView({ block: 'nearest' })
    })
  }
  return { show, dialog }
}

function clipboard(t, modal, announce) {
  const pending = new WeakMap()
  return async (trigger, value) => {
    try {
      await navigator.clipboard.writeText(value)
    } catch {
      const fallback = element('textarea')
      const message = t(
        '원문을 선택했습니다. 복사해 주세요.',
        'Copy the selected text.',
        '選択したテキストをコピーしてください。',
      )
      fallback.setAttribute('aria-label', message)
      fallback.readOnly = true
      fallback.rows = Math.min(value.split('\n').length + 1, 14)
      fallback.value = value
      modal.show('copy', message, fallback)
      fallback.select()
      return
    }
    announce(t('복사했습니다.', 'Copied.', 'コピーしました。'))
    const use = $('use', trigger)
    if (!pending.has(trigger)) trigger.dataset.copied = use.getAttribute('href')
    clearTimeout(pending.get(trigger))
    use.setAttribute('href', '#kd-icon-check')
    const timer = setTimeout(() => {
      use.setAttribute('href', trigger.dataset.copied)
      delete trigger.dataset.copied
      pending.delete(trigger)
    }, 1500)
    pending.set(trigger, timer)
  }
}

// Store IDs from the manifest, not paths or arbitrary query strings. Link
// resolution follows renamed pages. Deleted entries remain removable.
function initLibrary(data, t, modal, announce) {
  const { site, page, pages } = data
  const key = JSON.stringify(['tora.saved', site.id, page.locale || site.lang, site.storageEdition])
  function read() {
    try {
      const rows = JSON.parse(storage(key) || '[]')
      if (Array.isArray(rows))
        return rows.filter(
          (row) =>
            typeof row?.id === 'string' &&
            typeof row.section === 'string' &&
            typeof row.label === 'string' &&
            typeof row.query === 'string',
        )
    } catch {
      /* Invalid stored data should not disable the reader. */
    }
    return []
  }
  let saved = read()
  const query = () => {
    const params = new URLSearchParams(data.pageChoices || {})
    params.sort()
    return params.toString()
  }
  const find = (section) =>
    saved.find((row) => row.id === page.id && row.section === section && row.query === query())
  function update() {
    for (const trigger of all('[data-save]')) {
      const section = trigger.dataset.save
      const active = !!find(section)
      const title = active
        ? t('저장 취소', 'Remove from saved', '保存を解除')
        : section
          ? t('섹션 저장', 'Save section', 'セクションを保存')
          : t('문서 저장', 'Save page', 'ページを保存')
      trigger.setAttribute('aria-pressed', String(active))
      const label = $('span', trigger)
      if (label) label.textContent = title
      trigger.setAttribute(
        'aria-label',
        section ? title + ' · ' + document.getElementById(section).getAttribute('aria-label') : title,
      )
      trigger.title = title
    }
  }
  const list = element('div', 'kd-saved')
  function commit(message) {
    const stored = storage(key, JSON.stringify(saved))
    update()
    announce(
      stored
        ? message
        : t(
            '현재 탭에서만 변경했습니다.',
            'Changes apply only to this tab.',
            '変更はこのタブにのみ反映されます。',
          ),
    )
  }
  function render() {
    list.replaceChildren()
    if (!saved.length) {
      list.textContent = t(
        '더보기에서 문서를 저장하거나 소제목 옆의 책갈피를 누르세요.',
        'Save a page from More options or use the bookmark beside a heading.',
        '「その他」からページを保存するか、見出しの横のブックマークを押してください。',
      )
    }
    for (const item of saved) {
      const entry = element('div', 'kd-entry')
      const doc = pages.find((candidate) => candidate.id === item.id)
      const link = element(doc ? 'a' : 'span', '', item.label)
      if (doc) {
        const url = new URL(doc.url, document.baseURI)
        url.hash = item.section
        url.search = item.query
        link.href = url.href
      }
      const options = [...new URLSearchParams(item.query)].map(([axis, key]) => {
        const option = data.axes?.[axis]?.options?.[key]
        return option?.labels?.[site.lang] || option?.label || key
      })
      const detail = doc
        ? [item.section && doc.title, ...options].filter(Boolean).join(' · ')
        : t('더 이상 제공되지 않는 문서', 'Page unavailable', 'このページは現在表示できません')
      if (detail) link.append(element('small', '', detail))
      const remove = button('close', t('저장 취소', 'Remove', '削除') + ' · ' + item.label, () => {
        const index = saved.indexOf(item)
        saved.splice(index, 1)
        commit(t('저장을 취소했습니다.', 'Removed.', '保存を解除しました。'))
        render()
        const remaining = all('button', list)
        const next = remaining[index] || remaining.at(-1) || $('[data-close]', modal.dialog)
        next.focus()
      })
      entry.append(link, remove)
      list.append(entry)
    }
  }
  const opener = $('[data-library]')
  opener.addEventListener('click', () => {
    render()
    closeTools()
    modal.show('saved', opener.title, list)
  })
  for (const trigger of all('[data-save]')) {
    const section = trigger.dataset.save
    trigger.addEventListener('click', () => {
      if (!section) closeTools()
      const item = find(section)
      if (item) {
        saved.splice(saved.indexOf(item), 1)
        commit(t('저장을 취소했습니다.', 'Removed.', '保存を解除しました。'))
      } else {
        const label = section ? document.getElementById(section).textContent.trim() : page.title
        saved.unshift({ id: page.id, section, label, query: query() })
        commit(t('저장한 문서에 추가했습니다.', 'Added to saved pages.', '保存したページに追加しました。'))
      }
    })
  }
  update()
  document.addEventListener('kd:change', update)
  window.addEventListener('storage', (event) => {
    if (event.key !== key) return
    saved = read()
    update()
    if (list.isConnected) render()
  })
}

function initOutline(data, t, copy) {
  const headings = all('#kd-content :is(h2, h3)[id]')
  function revealSection() {
    if (!location.hash) return
    let target
    try {
      target = decodeURIComponent(location.hash.slice(1))
    } catch {
      return
    }
    let inSection = false
    for (const item of all('#kd-content :is(h2, h3)[id], #kd-content .folded pre')) {
      if (item.tagName !== 'PRE') {
        inSection = item.id === target
      } else if (inSection && !item.closest('[hidden]')) {
        item.dispatchEvent(new Event('kd:reveal'))
      }
    }
  }
  revealSection()
  window.addEventListener('hashchange', revealSection)
  for (const heading of headings) {
    const label = heading.textContent.trim()
    heading.setAttribute('aria-label', label)
    if (!heading.querySelector('a, button, input')) {
      const anchor = element('a', 'kd-anchor')
      anchor.href = '#' + encodeURIComponent(heading.id)
      anchor.append(...heading.childNodes)
      heading.append(anchor)
    } else {
      const text = element('span', 'kd-heading-text')
      text.append(...heading.childNodes)
      heading.append(text)
    }
    const actions = element('span', 'kd-section-tools')
    const link = button(
      'link',
      t('섹션 링크 복사', 'Copy section link', 'セクションのリンクをコピー') + ' · ' + label,
    )
    const save = button('save', t('섹션 저장', 'Save section', 'セクションを保存'))
    link.dataset.copyLink = save.dataset.save = heading.id
    actions.append(link, save)
    heading.append(actions)
  }
  for (const trigger of all('[data-copy-link]')) {
    trigger.addEventListener('click', () => {
      if (!trigger.dataset.copyLink) closeTools()
      const url = new URL(location.href)
      url.username = ''
      url.password = ''
      url.search = new URLSearchParams(data.pageChoices || {})
      url.hash = trigger.dataset.copyLink
      if (url.protocol === 'file:') {
        // Offline bundles have no public origin. A path relative to the help
        // folder keeps the user's machine name and home directory private.
        const base = new URL(data.site.wikiBase || data.site.base || './', url)
        const path = url.pathname.startsWith(base.pathname)
          ? url.pathname.slice(base.pathname.length)
          : data.page.url
        copy(trigger, (path || './') + url.search + url.hash)
      } else copy(trigger, url.href)
    })
  }

  const layout = $('.kd-layout')
  const toc = $('.kd-toc')
  const minimumHeadings = data.page.toc === true ? 1 : 2
  const items = toc
    ? all('a', toc).map((link) => ({
        link,
        heading: document.getElementById(decodeURIComponent(link.hash.slice(1))),
      }))
    : []
  const mobile = $('.kd-mobile')
  const currentTitle = $('.kd-mobile summary span')
  const mast = $('.kd-mast')
  const progress = $('.kd-progress')
  const main = $('#kd-main')
  const article = $('#kd-content')
  let visible = []
  let active = null
  let pending = false
  let needsLayout = false
  let target = 0
  let lead = 0
  let shown = 0
  let lastFrame = null
  let tolerance = 0

  function refresh() {
    const offset = mast.offsetHeight
    if (root.style.getPropertyValue('--kd-head') !== offset + 'px') {
      root.style.setProperty('--kd-head', offset + 'px')
    }
    const end = article.getBoundingClientRect().bottom
    const start = main.getBoundingClientRect().top
    const height = window.innerHeight
    const length = end - start
    const wasHidden = progress.hidden
    progress.hidden = length < height * 1.5
    if (!progress.hidden) {
      const fraction = (offset - start) / (length - height + offset)
      target = Math.max(0, Math.min(fraction, 1))
      tolerance = 0.35 / window.innerWidth
      if (wasHidden) shown = target
    }
    if (visible.length < minimumHeadings) return
    // A short last section can share the bottom scroll position with the
    // previous heading. Honor the chosen anchor while it is still on screen.
    const atEnd = window.scrollY + height >= root.scrollHeight - 1
    let current = visible[0]
    for (const entry of visible) {
      const top = entry.heading.getBoundingClientRect().top
      if (atEnd && entry.link.hash === location.hash && top >= offset - 1 && top < height) {
        current = entry
        break
      }
      if (top <= offset + 42 || (atEnd && start < offset - 1)) current = entry
      else if (!atEnd) break
    }
    if (current === active) return
    active?.link.removeAttribute('aria-current')
    active = current
    active.link.setAttribute('aria-current', 'location')
    currentTitle.textContent = active.link.textContent
    scrollActive()
  }
  function scrollActive() {
    if (!active || !toc.clientHeight) return
    const box = active.link.getBoundingClientRect()
    const panel = toc.getBoundingClientRect()
    if (box.top < panel.top) toc.scrollTop -= panel.top - box.top
    else if (box.bottom > panel.bottom) toc.scrollTop += box.bottom - panel.bottom
  }
  function paint(now) {
    // While the bar catches up, leave the article and outline geometry alone.
    if (needsLayout) {
      needsLayout = false
      refresh()
    }
    pending = false
    if (!progress.hidden && allowMotion.matches && Math.abs(target - shown) > tolerance) {
      // Two exponential filters, integrated together so both ends ease
      // smoothly at any refresh rate. Discard old momentum on reversal.
      if (lead < Math.min(shown, target) || lead > Math.max(shown, target)) lead = shown
      const elapsed = lastFrame === null ? 1000 / 60 : now - lastFrame
      const step = elapsed / 38
      const decay = Math.exp(-step)
      shown = target + (shown - target + (lead - target) * step) * decay
      lead = target + (lead - target) * decay
      lastFrame = now
      pending = true
      requestAnimationFrame(paint)
    } else {
      shown = lead = target
      lastFrame = null
    }
    if (!progress.hidden) progress.style.transform = 'scaleX(' + shown + ')'
  }
  function schedule() {
    needsLayout = true
    if (pending) return
    pending = true
    requestAnimationFrame(paint)
  }
  function sync() {
    visible = items.filter((item) => {
      item.link.hidden = !item.heading || !!item.heading.closest('[hidden]')
      return !item.link.hidden
    })
    if (toc) {
      toc.hidden = mobile.hidden = visible.length < minimumHeadings
      if (mobile.hidden) mobile.open = false
      layout.classList.toggle('has-toc', !toc.hidden)
    }
    schedule()
  }
  window.addEventListener('scroll', schedule, { passive: true })
  window.addEventListener('resize', schedule)
  if (typeof ResizeObserver === 'function') {
    const observer = new ResizeObserver(schedule)
    for (const target of [mast, main]) observer.observe(target)
  }
  if (toc) {
    // Reuse the same set of links so each breakpoint sees the same filtered outline.
    const small = matchMedia('(max-width: 1120px)')
    function positionOutline() {
      mobile.open = false
      const parent = small.matches ? mobile : layout
      if (toc.parentElement !== parent) parent.append(toc)
      schedule()
      scrollActive()
    }
    small.addEventListener('change', positionOutline)
    positionOutline()
    if (typeof ResizeObserver === 'function') new ResizeObserver(scrollActive).observe(toc)
    mobile.addEventListener('toggle', () => {
      if (mobile.open) scrollActive()
    })
    toc.addEventListener('click', (event) => {
      const link = event.target.closest('a')
      if (!link || !mobile.open || event.metaKey || event.ctrlKey || event.shiftKey) return
      mobile.open = false
      const target = items.find((item) => item.link === link)?.heading
      if (target) {
        target.tabIndex = -1
        target.focus({ preventScroll: true })
      }
    })
  }
  document.addEventListener('kd:change', sync)
  sync()
}

export function initReader(data) {
  const t = localize(data.site.lang)
  const modal = createDialog()
  const status = $('.kd-status')
  let timer
  function announce(message) {
    clearTimeout(timer)
    const container = modal.dialog.open ? modal.dialog : document.body
    if (status.parentElement !== container) container.append(status)
    status.textContent = message
    for (const animation of status.getAnimations?.() || []) {
      if (animation.animationName === 'kd-notice') animation.currentTime = 0
    }
    timer = setTimeout(() => {
      status.textContent = ''
    }, 1800)
  }
  const copy = clipboard(t, modal, announce)
  initMenus()
  initNavigation(data)
  for (const table of all('#kd-content table')) {
    const wrapper = element('div', 'kd-table')
    table.replaceWith(wrapper)
    wrapper.append(table)
  }
  for (const pre of all('#kd-content pre')) enhanceCode(pre, t, modal, copy, { element, icon, button })
  initOutline(data, t, copy)
  initLibrary(data, t, modal, announce)
  root.classList.add('kd-ready')
}
