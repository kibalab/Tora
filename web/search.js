import { localize } from './i18n.js'
import { createSearch, matchRanges, resultURL } from './rank.js'

function el(tag, cls = '', text = '') {
  const node = document.createElement(tag)
  if (cls) node.className = cls
  if (text) node.textContent = text
  return node
}

function glyph(name) {
  const ns = 'http://www.w3.org/2000/svg'
  const svg = document.createElementNS(ns, 'svg')
  svg.setAttribute('class', 'kd-icon')
  svg.setAttribute('width', '18')
  svg.setAttribute('height', '18')
  svg.setAttribute('aria-hidden', 'true')
  const use = document.createElementNS(ns, 'use')
  use.setAttribute('href', '#kd-icon-' + name)
  svg.append(use)
  return svg
}

function button(text, click, icon) {
  const target = el('button')
  target.type = 'button'
  if (icon) {
    target.title = text
    target.setAttribute('aria-label', text)
    target.append(glyph(icon))
  } else target.textContent = text
  target.addEventListener('click', click)
  return target
}

function input(label) {
  const box = el('input')
  box.type = 'search'
  box.placeholder = label
  box.autocomplete = 'off'
  box.autocapitalize = 'off'
  box.spellcheck = false
  box.setAttribute('aria-label', label)
  return box
}

function editing(box, render, onKey) {
  let composing = false
  box.addEventListener('compositionstart', () => {
    composing = true
  })
  box.addEventListener('compositionend', () => {
    composing = false
    render()
  })
  box.addEventListener('input', () => {
    if (!composing) render()
  })
  box.addEventListener('keydown', (e) => {
    if (!e.isComposing && !composing && e.keyCode !== 229) onKey(e)
  })
}

function highlight(parent, source, terms, limit = 0) {
  const spans = matchRanges(source, terms)
  const start = limit ? Math.max(0, (spans[0]?.[0] || 0) - 34) : 0
  const end = limit ? Math.min(source.length, start + limit) : source.length
  if (start) parent.append('…')
  let pos = start
  for (const [a, b] of spans) {
    if (a >= end) break
    parent.append(source.slice(pos, a), el('mark', '', source.slice(a, Math.min(end, b))))
    pos = b
  }
  parent.append(source.slice(pos, end))
  if (end < source.length) parent.append('…')
}

// Resolve recent page IDs against the current build. Never follow a link from storage.
function recent(data) {
  const key = JSON.stringify([
    'tora.history',
    data.site.id,
    data.page.locale || data.site.lang,
    data.site.storageEdition,
  ])
  let state = { enabled: false, pages: [], queries: [] }
  try {
    const saved = JSON.parse(localStorage.getItem(key))
    if (saved?.enabled === true && Array.isArray(saved.pages) && Array.isArray(saved.queries)) {
      state = {
        enabled: true,
        pages: saved.pages.filter((item) => typeof item === 'string').slice(0, 6),
        queries: saved.queries.filter((item) => typeof item === 'string' && item.length <= 200).slice(0, 6),
      }
    }
  } catch {
    /* A private browser may deny local storage. */
  }
  function save() {
    try {
      if (state.enabled) localStorage.setItem(key, JSON.stringify(state))
      else localStorage.removeItem(key)
    } catch {
      /* Keep the current tab's state in memory. */
    }
  }
  function remember(list, value) {
    if (!state.enabled || !value) return
    state[list] = [value, ...state[list].filter((item) => item !== value)].slice(0, 6)
    save()
  }
  remember('pages', data.page.id)
  return {
    state,
    toggle(enabled) {
      state.enabled = enabled
      if (enabled) remember('pages', data.page.id)
      else this.clear()
    },
    query(value) {
      remember('queries', value)
    },
    remove(list, value) {
      state[list] = state[list].filter((item) => item !== value)
      save()
    },
    clear() {
      state.queries = []
      state.pages = []
      save()
    },
  }
}

function preview(hit, t) {
  const { row, terms, changed } = hit
  const container = el('div', 'ks-preview')
  if (row.body || row.description) {
    const p = el('p')
    highlight(p, row.body || row.description, terms)
    container.append(p)
  }
  if (row.code) {
    const pre = el('pre')
    pre.tabIndex = 0
    highlight(pre, row.code, terms)
    container.append(pre)
    if (!changed && row.copy !== false) {
      const copy = button(t('전체 코드 복사', 'Copy full code', 'コード全体をコピー'), async () => {
        try {
          await navigator.clipboard.writeText(row.code)
          copy.textContent = t('복사됨', 'Copied', 'コピーしました')
        } catch {
          const range = document.createRange()
          range.selectNodeContents(pre)
          const selection = window.getSelection()
          selection.removeAllRanges()
          selection.addRange(range)
          copy.textContent = t(
            '선택한 코드를 직접 복사하세요',
            'Copy selected text manually',
            '選択したテキストを手動でコピーしてください',
          )
        }
      })
      copy.setAttribute('aria-live', 'polite')
      container.append(copy)
    }
  }
  return container
}

function contextText(data, when) {
  return Object.entries(when || {})
    .map(([id, value]) => {
      const option = data.axes?.[id]?.options?.[value]
      return option?.labels?.[data.site.lang] || option?.label || value
    })
    .join(' · ')
}

function navigationIcons() {
  const icons = new Map()
  for (const link of document.querySelectorAll('.kd-rail a[data-page-id]')) {
    const icon = link.querySelector('svg.kd-icon')
    if (icon) icons.set(link.dataset.pageId, icon)
  }
  return icons
}

function describePage(link, row, icons) {
  const icon = icons.get(row.id)?.cloneNode(true) ?? glyph('file')
  link.append(icon, el('strong', '', row.title))
  if (row.group) link.append(el('small', '', row.group))
  link.title = [row.title, row.group].filter(Boolean).join(' · ')
}

function returnFocus(trigger) {
  const summary = trigger?.closest?.('details:not([open])')?.querySelector('summary')
  const target = summary || trigger
  target?.focus({ preventScroll: true })
}

function describe(link, hit, data, t) {
  const { row, terms, changed, symbol } = hit
  const label = el('strong')
  highlight(label, row.title, terms)
  if (row.label && row.label !== row.title) {
    label.append(el('span', 'ks-divider', '›'))
    highlight(label, row.label, terms)
  }
  const breadcrumb = [row.group, symbol, contextText(data, row.when)].filter(Boolean)
  if (changed) breadcrumb.unshift(t('조건 변경 후 이동', 'Switch & open', '条件を切り替えて開く'))
  if (breadcrumb.length) {
    const meta = el('span', 'ks-meta')
    highlight(meta, breadcrumb.join(' · '), terms)
    link.append(meta)
  }
  link.append(label)
  const snippet = el('span', 'ks-snippet')
  const source = terms.length
    ? [row.body, row.code, row.description].find((text) => text && matchRanges(text, terms).length)
    : ''
  if (source || row.description) {
    highlight(snippet, source || row.description, terms, 120)
    link.append(snippet)
  }
}

function historyItems(target, history, data, t, search, refresh) {
  if (!history.state.enabled) return
  for (const name of ['queries', 'pages']) {
    const items = history.state[name]
    if (!items.length) continue
    const block = el('div', 'ks-history')
    block.append(
      el(
        'strong',
        '',
        name === 'queries'
          ? t('최근 검색', 'Recent searches', '最近の検索')
          : t('최근 열람', 'Recently viewed', '最近見たページ'),
      ),
    )
    for (const value of items) {
      const chip = el('span')
      let label
      if (name === 'queries') {
        label = value
        chip.append(button(value, () => search(value)))
      } else {
        const page = data.index.find(
          (row) =>
            row.id === value &&
            Object.entries(row.when || {}).every(([id, val]) =>
              Array.isArray(val) ? val.includes(data.choices?.[id]) : data.choices?.[id] === val,
            ),
        )
        if (!page) continue
        label = page.title
        const a = el('a', '', label)
        a.href = page.url
        a.addEventListener('click', () => target.closest('dialog').close())
        chip.append(a)
      }
      chip.append(
        button(
          t('삭제', 'Remove', '削除') + ' · ' + label,
          () => {
            history.remove(name, value)
            refresh()
          },
          'close',
        ),
      )
      block.append(chip)
    }
    if (block.children.length > 1) target.append(block)
  }
}

export function initSearch(data) {
  const t = localize(data.site.lang)
  const opener = document.querySelector('[data-search]')
  const hideFind = initFind(t)
  if (!opener || !data.index?.length) {
    if (opener) opener.hidden = true
    return
  }

  const info = t('문서 검색', 'Search documentation', 'ドキュメントを検索')
  const icons = navigationIcons()
  opener.setAttribute('aria-keyshortcuts', 'Control+k Meta+k /')
  opener.setAttribute('aria-haspopup', 'dialog')
  const dialog = el('dialog', 'ks-dialog')
  dialog.setAttribute('aria-label', info)
  const bar = el('div', 'ks-bar')
  const query = input(info)
  query.placeholder = t(
    '제목, 본문, 명령어 검색',
    'Search titles, text, commands',
    'タイトル、本文、コマンドを検索',
  )
  query.maxLength = 200
  query.setAttribute('role', 'combobox')
  query.setAttribute('aria-autocomplete', 'list')
  query.setAttribute('aria-expanded', 'true')
  query.setAttribute('aria-haspopup', 'grid')
  query.setAttribute('aria-controls', 'ks-grid')
  const filters = el('div', 'ks-filters')
  const scroll = el('div', 'ks-scroll')
  const above = el('div')
  const grid = el('div', 'ks-grid')
  grid.id = 'ks-grid'
  grid.setAttribute('role', 'grid')
  grid.setAttribute('aria-label', t('검색 결과', 'Results', '検索結果'))
  const below = el('div', 'ks-below')
  const footer = el('div', 'ks-footer')
  footer.id = 'ks-history-settings'
  footer.hidden = true
  const history = recent(data)
  const historyLabel = el('label')
  const enabled = el('input')
  enabled.type = 'checkbox'
  enabled.checked = history.state.enabled
  historyLabel.append(
    enabled,
    t('이 기기에 기록 저장', 'Save history on this device', 'この端末に履歴を保存'),
  )
  const clear = button(t('기록 전체 삭제', 'Clear history', '履歴をすべて削除'), () => {
    history.clear()
    refresh()
  })
  const count = el('span')
  count.setAttribute('role', 'status')
  const caption = el('div', 'ks-caption')
  const preferences = button(
    t('검색 기록 설정', 'History settings', '履歴の設定'),
    () => showPreferences(footer.hidden),
    'history',
  )
  preferences.className = 'ks-history-toggle'
  preferences.setAttribute('aria-controls', footer.id)
  function showPreferences(open) {
    footer.hidden = !open
    preferences.setAttribute('aria-expanded', String(open))
  }
  const hint = el('span', 'ks-hint')
  for (const [key, action] of [
    ['↑↓', t('이동', 'Move', '移動')],
    ['↵', t('열기', 'Open', '開く')],
    ['Esc', t('닫기', 'Close', '閉じる')],
  ]) {
    const pair = el('span')
    pair.append(el('kbd', '', key), ' ' + action)
    hint.append(pair)
  }
  const reset = button(t('검색어 지우기', 'Clear search', '検索語をクリア'), () => choose(''), 'close')
  reset.className = 'ks-reset'
  const dismiss = button(t('닫기', 'Close', '閉じる'), () => dialog.close())
  dismiss.className = 'ks-dismiss'
  bar.append(glyph('search'), query, reset, dismiss)
  caption.append(count, hint, preferences)
  scroll.append(above, grid, below)
  footer.append(historyLabel, clear)
  dialog.append(bar, caption, footer, filters, scroll)
  document.body.append(dialog)

  const kinds = {
    command: t('명령어', 'Commands', 'コマンド'),
    setting: t('설정', 'Settings', '設定'),
    guide: t('가이드', 'Guides', 'ガイド'),
    shortcut: t('단축키', 'Shortcuts', 'ショートカット'),
    function: t('함수', 'Functions', '関数'),
    error: t('오류', 'Errors', 'エラー'),
    api: 'API',
    config: t('설정', 'Configuration', '構成'),
    code: t('코드', 'Code', 'コード'),
    reference: t('참조', 'Reference', 'リファレンス'),
    permission: t('권한', 'Permissions', '権限'),
    event: t('이벤트', 'Events', 'イベント'),
    concept: t('개념', 'Concepts', '概念'),
    directive: t('지시문', 'Directives', 'ディレクティブ'),
    class: t('클래스', 'Classes', 'クラス'),
    method: t('메서드', 'Methods', 'メソッド'),
    type: t('타입', 'Types', '型'),
    field: t('필드', 'Fields', 'フィールド'),
    codec: t('코덱', 'Codecs', 'コーデック'),
    package: t('패키지', 'Packages', 'パッケージ'),
  }
  let search, active, trigger, nextBatch
  let filter = ''
  let expand = false
  let serial = 0

  function select(item, reveal = true) {
    active?.setAttribute('aria-selected', 'false')
    active = item
    if (!active) {
      query.removeAttribute('aria-activedescendant')
      return
    }
    active.setAttribute('aria-selected', 'true')
    query.setAttribute('aria-activedescendant', active.id)
    if (reveal) active.scrollIntoView({ block: 'nearest' })
  }
  function choose(text) {
    query.value = text
    query.focus()
    refresh()
  }
  function result(hit, extra) {
    const item = el('div', 'ks-row' + (extra ? ' ks-extra' : ''))
    item.id = 'ks-row-' + ++serial
    item.setAttribute('role', 'row')
    const main = el('div')
    main.setAttribute('role', 'gridcell')
    const link = el('a', 'ks-link')
    link.href = resultURL(hit.row)
    link.addEventListener('click', () => {
      history.query(query.value.trim())
      dialog.close()
    })
    link.addEventListener('focus', () => select(item, false))
    if (hit.terms.length) describe(link, hit, data, t)
    else describePage(link, hit.row, icons)
    main.append(link)
    item.append(main)
    if (!hit.terms.length) return item
    const actions = el('div', 'ks-actions')
    actions.setAttribute('role', 'gridcell')
    if (hit.row.body || hit.row.code || hit.row.description?.length > 120) {
      const toggle = button(t('미리보기', 'Preview', 'プレビュー'), () => {
        const panel = item.querySelector('.ks-preview')
        if (panel) panel.remove()
        else {
          const next = preview(hit, t)
          next.setAttribute('role', 'gridcell')
          item.append(next)
          next.scrollIntoView({ block: 'nearest' })
        }
        toggle.setAttribute('aria-expanded', String(!panel))
      })
      toggle.setAttribute('aria-expanded', 'false')
      actions.append(toggle)
    }
    item.append(actions)
    return item
  }
  function addGroup([first, ...rest]) {
    const main = result(first, false)
    if (rest.length) {
      const extra = []
      const title = t('같은 문서의 다른 결과', 'More results on this page', 'このページのほかの結果')
      const more = button('+' + rest.length, () => {
        if (!extra.length) {
          extra.push(...rest.map((hit) => result(hit, true)))
          main.after(...extra)
        }
        const open = more.getAttribute('aria-expanded') === 'true'
        if (open && extra.includes(active)) select(main, false)
        for (const item of extra) item.hidden = open
        more.setAttribute('aria-expanded', String(!open))
      })
      more.title = title
      more.append(glyph('down'))
      more.setAttribute('aria-label', title + ' (' + rest.length + ')')
      more.setAttribute('aria-expanded', 'false')
      main.querySelector('.ks-actions').prepend(more)
    }
    grid.append(main)
  }
  function refresh() {
    search ??= createSearch(data.index, data.aliases)
    const text = query.value.trim()
    const browsing = !text
    dialog.classList.toggle('ks-browse', browsing)
    if (browsing) {
      filter = ''
      expand = false
    } else showPreferences(false)
    reset.hidden = !query.value
    preferences.hidden = !browsing
    hint.hidden = browsing
    const {
      groups,
      kinds: types,
      filter: chosen,
      suggestion,
      other,
    } = search(text, { choices: data.choices, kind: filter, expand })
    filter = chosen
    filters.replaceChildren()
    caption.querySelector('.ks-scope')?.remove()
    if (text && types.length > 1) {
      for (const key of ['', ...types]) {
        const chip = button(key ? kinds[key] || key : t('전체', 'All', 'すべて'), () => {
          filter = key
          choose(text)
        })
        chip.setAttribute('aria-pressed', String(key === filter))
        filters.append(chip)
      }
    }
    if (text && other) {
      const scope = button(t('다른 조건 포함', 'Include other options', 'ほかの条件も含める'), () => {
        expand = !expand
        choose(text)
      })
      scope.className = 'ks-scope'
      scope.setAttribute('aria-pressed', String(expand))
      if (filters.children.length) filters.append(scope)
      else count.after(scope)
    }
    filters.hidden = !filters.children.length
    clear.hidden = !(history.state.pages.length || history.state.queries.length)
    above.replaceChildren()
    grid.replaceChildren()
    below.replaceChildren()
    if (!text) historyItems(above, history, data, t, choose, () => choose(''))
    if (!groups.length) {
      const empty = el('div', 'ks-empty')
      empty.append(
        el('strong', '', t('일치하는 문서가 없습니다', 'No matches', '該当するページがありません')),
      )
      if (suggestion)
        empty.append(
          button(t('다시 검색', 'Search instead', '再検索') + ' · ' + suggestion, () => choose(suggestion)),
        )
      if (text && other && !expand)
        empty.append(
          button(t('다른 조건에서 찾기', 'Search all options', 'すべての条件で検索'), () => {
            expand = true
            choose(text)
          }),
        )
      if (text) {
        const all = button(t('전체 문서 보기', 'Show all pages', '全ページを表示'), () => choose(''))
        all.className = 'ks-reset-all'
        empty.append(all)
      }
      above.append(empty)
    }
    const status = browsing
      ? t('전체 문서', 'All pages', '全ページ')
      : groups.length + t('개 문서', groups.length === 1 ? ' page' : ' pages', ' ページ')
    if (count.textContent !== status) count.textContent = status
    let shown = 0
    function appendBatch() {
      const before = shown
      const chunk = groups.slice(shown, shown + 20)
      chunk.forEach(addGroup)
      shown += chunk.length
      below.replaceChildren()
      nextBatch = shown < groups.length ? appendBatch : null
      if (nextBatch) below.append(button(t('더 보기', 'Load more', 'さらに表示'), nextBatch))
      if (before) {
        select(grid.querySelectorAll('.ks-row:not(.ks-extra)')[before])
        query.focus({ preventScroll: true })
      }
    }
    appendBatch()
    scroll.scrollTop = 0
    select(grid.firstElementChild, false)
  }

  enabled.addEventListener('change', () => {
    history.toggle(enabled.checked)
    refresh()
  })
  grid.addEventListener('pointermove', (e) => {
    if (e.pointerType !== 'mouse') return
    const row = e.target.closest('.ks-link')?.closest('.ks-row')
    if (row && row !== active) select(row, false)
  })
  editing(query, refresh, (e) => {
    if (e.key === 'Enter' && active) {
      e.preventDefault()
      active.querySelector('a').click()
    } else if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault()
      const items = [...grid.querySelectorAll('.ks-row:not([hidden])')]
      if (e.key === 'ArrowDown' && active === items.at(-1) && nextBatch) {
        nextBatch()
        return
      }
      if (items.length)
        select(items[(items.indexOf(active) + (e.key === 'ArrowUp' ? -1 : 1) + items.length) % items.length])
    } else if (e.key === 'Escape') {
      e.preventDefault()
      dialog.close()
    }
  })
  function open() {
    if (dialog.open) return
    hideFind()
    trigger = document.activeElement
    document.dispatchEvent(new Event('kd:close-menus'))
    if (document.querySelector('dialog[open]')) return
    if (!trigger || trigger === document.body || trigger.closest('dialog')) trigger = opener
    // Native dialog focus restoration must also work when a shortcut was
    // invoked from the document body or from a menu we just collapsed.
    returnFocus(trigger)
    filter = ''
    expand = false
    showPreferences(false)
    query.value = ''
    refresh()
    dialog.showModal()
    query.focus()
  }
  opener.addEventListener('click', open)
  dialog.addEventListener('close', () => {
    // The native dialog normally restores focus immediately. Its queued
    // close event must not pull focus back from a newly activated control.
    if (!dialog.open && document.activeElement === document.body) returnFocus(trigger)
  })
  dialog.addEventListener('click', (e) => {
    if (e.target !== dialog) return
    const r = dialog.getBoundingClientRect()
    if (e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom) dialog.close()
  })
  document.addEventListener('kd:change', () => {
    if (dialog.open) refresh()
  })
  document.addEventListener('keydown', (e) => {
    if (
      e.defaultPrevented ||
      e.isComposing ||
      e.keyCode === 229 ||
      e.altKey ||
      e.shiftKey ||
      e.target.isContentEditable ||
      e.target.closest?.('input,textarea,select,dialog,[role="textbox"]')
    )
      return
    const shortcut =
      (e.metaKey !== e.ctrlKey && e.key.toLowerCase() === 'k') || (!e.metaKey && !e.ctrlKey && e.key === '/')
    if (shortcut && !document.querySelector('dialog[open]')) {
      e.preventDefault()
      open()
    }
  })
}

// Work with live DOM Ranges so syntax highlighting and copyable source stay intact.
function findRanges(article, text) {
  const ranges = []
  if (!text) return ranges
  const blocks = new Map()
  const walker = document.createTreeWalker(article, NodeFilter.SHOW_TEXT)
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    const parent = node.parentElement
    if (
      parent.closest(
        '[hidden], [aria-hidden=true], [inert], button, select, script, style, summary, textarea, svg title, svg desc',
      )
    )
      continue
    if (parent.checkVisibility && !parent.checkVisibility({ visibilityProperty: true })) continue
    const container = parent.closest('p, h2, h3, h4, h5, h6, pre, li, td, th, dd, dt, figcaption') || parent
    if (!blocks.has(container)) blocks.set(container, { content: '', nodes: [] })
    const block = blocks.get(container)
    block.nodes.push({ node, offset: block.content.length })
    block.content += node.data
  }
  for (const { content, nodes } of blocks.values()) {
    let i = 0
    for (const [a, b] of matchRanges(content, [text])) {
      while (i + 1 < nodes.length && nodes[i + 1].offset <= a) i++
      const range = document.createRange()
      range.setStart(nodes[i].node, a - nodes[i].offset)
      while (i + 1 < nodes.length && nodes[i + 1].offset < b) i++
      range.setEnd(nodes[i].node, b - nodes[i].offset)
      ranges.push(range)
    }
  }
  return ranges
}

function initFind(t) {
  const trigger = document.querySelector('[data-find]')
  const article = document.getElementById('kd-content')
  if (!trigger || !article) return () => {}
  const label = t('이 문서에서 찾기', 'Find in this page', 'ページ内を検索')
  const panel = el('div', 'ks-find')
  panel.hidden = true
  panel.setAttribute('role', 'search')
  panel.setAttribute('aria-label', label)
  const box = input(label)
  const status = el('span')
  status.setAttribute('role', 'status')
  const prev = button(t('이전 일치 항목', 'Previous match', '前の一致箇所'), () => move(-1), 'down')
  const next = button(t('다음 일치 항목', 'Next match', '次の一致箇所'), () => move(1), 'down')
  prev.className = 'ks-prev'
  const highlights = globalThis.CSS?.highlights
  let matches = []
  let position = 0
  function reset() {
    highlights?.delete('ks-hits')
    highlights?.delete('ks-current')
    if (!highlights && getSelection()?.rangeCount && matches.includes(getSelection().getRangeAt(0))) {
      getSelection().removeAllRanges()
    }
  }
  function hide() {
    if (panel.hidden) return
    panel.hidden = true
    reset()
    returnFocus(trigger)
  }
  function move(delta) {
    if (!matches.length) return
    position = (position + delta + matches.length) % matches.length
    status.textContent = position + 1 + ' / ' + matches.length
    const range = matches[position]
    const parent = range.startContainer.parentElement
    parent.dispatchEvent(new CustomEvent('kd:reveal', { bubbles: true }))
    if (highlights) {
      const current = new Highlight(range)
      current.priority = 1
      highlights.set('ks-current', current)
    } else {
      const selection = getSelection()
      selection.removeAllRanges()
      selection.addRange(range)
    }
    const pre = parent.closest('pre, .kd-diagram-pane')
    if (pre) {
      const bounds = pre.getBoundingClientRect()
      const target = range.getBoundingClientRect()
      if (target.left < bounds.left || target.right > bounds.right)
        pre.scrollLeft += target.left - bounds.left - 16
      if (target.top < bounds.top || target.bottom > bounds.bottom)
        pre.scrollTop += target.top - bounds.top - 16
    }
    window.scrollBy({ top: range.getBoundingClientRect().top - window.innerHeight / 2, behavior: 'instant' })
  }
  function refresh() {
    reset()
    const text = box.value.trim()
    matches = findRanges(article, text)
    status.textContent = text ? '0 / 0' : ''
    prev.disabled = next.disabled = !matches.length
    position = 0
    if (highlights && matches.length) {
      const all = new Highlight()
      for (const range of matches) all.add(range)
      highlights.set('ks-hits', all)
    }
    move(0)
  }
  panel.append(box, status, prev, next, button(t('닫기', 'Close', '閉じる'), hide, 'close'))
  document.body.append(panel)
  editing(box, refresh, (e) => {
    if (e.key === 'Enter') {
      e.preventDefault()
      move(e.shiftKey ? -1 : 1)
    }
  })
  trigger.addEventListener('click', () => {
    document.dispatchEvent(new Event('kd:close-menus'))
    panel.hidden = false
    refresh()
    box.focus()
    box.select()
  })
  document.addEventListener('kd:change', () => {
    if (!panel.hidden) refresh()
  })
  document.addEventListener('keydown', (e) => {
    if (
      e.key === 'Escape' &&
      !e.isComposing &&
      e.keyCode !== 229 &&
      !panel.hidden &&
      !document.querySelector('dialog[open]')
    ) {
      e.preventDefault()
      hide()
    }
  })
  return hide
}
