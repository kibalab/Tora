import { localize } from './i18n.js'

export function resolveChoices(axes, requested = {}, recall = () => null, required = []) {
  const choices = {},
    available = {},
    stale = []
  const target = { ...requested }
  // A link to a dependent option can also specify its compatible parent.
  for (const [key, a] of Object.entries(axes).reverse()) {
    const op = a.options[target[key]]
    for (const [k, v] of Object.entries(op?.when || {})) {
      if (!Array.isArray(v)) target[k] ??= v
      else target[k] ??= [recall(k, target), axes[k].default, v[0]].find((option) => v.includes(option))
    }
  }
  for (const [id, a] of Object.entries(axes)) {
    const allowed = (available[id] = Object.keys(a.options).filter((key) =>
      Object.entries(a.options[key].when || {}).every(([k, v]) =>
        Array.isArray(v) ? v.includes(choices[k]) : choices[k] === v,
      ),
    ))
    const invalid = target[id] != null && !allowed.includes(target[id])
    if (
      (invalid || !allowed.length || a.dependsOn.some((k) => stale.includes(k))) &&
      (required.includes(id) || a.dependsOn.some((k) => stale.includes(k)))
    ) {
      stale.push(id)
      continue
    }
    const value = [target[id], recall(id, choices), a.default, allowed[0]].find((k) => allowed.includes(k))
    if (value) choices[id] = value
  }
  return { choices, available, stale }
}

export function initChoices(data) {
  const { axes, site } = data
  const t = localize(site.lang)
  const label = (opt) => opt.labels?.[site.lang] || opt.label
  const key = (k, selection) =>
    JSON.stringify(['tora.choice', site.id, k, ...axes[k].dependsOn.map((p) => selection[p])])
  const saved = new Map()
  const recall = (k, c) => {
    const id = key(k, c)
    try {
      return saved.get(id) ?? localStorage.getItem(id)
    } catch {
      return saved.get(id)
    }
  }
  const groups = [...document.querySelectorAll('[data-group]')]
  const required = groups.filter((g) => g.hasAttribute('data-required')).map((g) => g.dataset.group)
  for (const id of required) for (const k of axes[id].dependsOn) if (!required.includes(k)) required.push(k)
  const memory = () => {
    const q = Object.fromEntries(new URLSearchParams(location.search))
    let hash
    try {
      hash = decodeURIComponent(location.hash.slice(1))
    } catch {}
    const when = data.headings.find((h) => h.id === hash)?.when || {}
    for (const [k, v] of Object.entries(when)) q[k] ??= Array.isArray(v) ? v[0] : v
    return q
  }
  function select(k, v, source) {
    const next = { ...data.pageChoices, [k]: v }
    const reset = new Set([k])
    for (const [id, a] of Object.entries(axes))
      if (a.dependsOn.some((p) => reset.has(p))) {
        reset.add(id)
        delete next[id]
      }
    const url = new URL(location.href)
    for (const id in axes) url.searchParams.delete(id)
    for (const [id, val] of Object.entries(next)) url.searchParams.set(id, val)
    const h = data.headings.find((h) => '#' + encodeURIComponent(h.id) === url.hash)
    if (h && Object.keys(h.when).some((id) => reset.has(id) && h.when[id] !== next[id])) url.hash = ''
    try {
      history.pushState({}, '', url)
    } catch {}
    refresh(next)
    // The same axis may occur in several examples. The original control
    // follows its active code block, even when refresh rebuilds its buttons.
    source.querySelector('[aria-pressed=true]')?.focus({ preventScroll: true })
  }
  const links = new Map([...data.pages, ...data.locales, ...data.editions].map((p) => [p.url, p.axes]))
  const translations = [...document.querySelectorAll('[data-switch="language"] a')]
  function refresh(q) {
    const { choices, available, stale } = resolveChoices(axes, q, recall, required)
    // Search needs all axes. Bookmarks and links only need the destination's
    // controls, including any parents on which they depend.
    data.choices = choices
    data.pageChoices = Object.fromEntries(Object.entries(choices).filter(([id]) => data.page.axes.includes(id)))
    for (const [id, value] of Object.entries(choices)) {
      const name = key(id, choices)
      saved.set(name, value)
      try {
        localStorage.setItem(name, value)
      } catch {}
    }
    for (const box of document.querySelectorAll('[data-control]')) {
      const k = box.dataset.control,
        a = axes[k]
      const group = box.closest('[data-group]')
      const items = available[k].filter(
        (v) => !group || [...group.children].some((el) => el.dataset.case === v),
      )
      box.hidden = true
      box.replaceChildren()
      if (!items.length || (items.length < 2 && !stale.includes(k))) continue
      box.hidden = false
      box.setAttribute('role', 'group')
      box.setAttribute('aria-label', label(a))
      const title = document.createElement('span')
      title.textContent = label(a)
      box.append(title)
      for (const id of items) {
        const button = document.createElement('button')
        button.type = 'button'
        button.textContent = label(a.options[id])
        button.setAttribute('aria-pressed', String(id === choices[k]))
        button.onclick = () => select(k, id, box)
        box.append(button)
      }
      if (stale.includes(k)) {
        const warning = document.createElement('p')
        warning.setAttribute('role', 'alert')
        warning.textContent = t(
          '링크의 대상과 호환되지 않습니다. 지원 환경을 다시 선택하세요.',
          'Incompatible link. Choose a supported environment.',
          'リンク先の条件と一致しません。対応する環境を選び直してください。',
        )
        box.append(warning)
      }
    }
    for (const group of groups) {
      const id = group.dataset.group
      for (const node of group.querySelectorAll('[data-case]')) {
        const hide = node.dataset.case !== choices[id]
        if (node.hidden === hide) continue
        node.toggleAttribute('data-switched', !hide)
        node.hidden = hide
      }
      group.classList.add('kd-resolved')
    }
    for (const node of document.querySelectorAll('a[data-choice-link]')) {
      const url = new URL(node.dataset.choiceLink, document.baseURI)
      const requested = Object.fromEntries(url.searchParams)
      const target = url.search
        ? resolveChoices(axes, requested, (key) => choices[key]).choices
        : choices
      for (const key of links.get(node.dataset.choiceLink.split(/[?#]/)[0]))
        if (target[key] && !url.searchParams.has(key)) url.searchParams.set(key, target[key])
      node.href = url.href
    }
    // Keep shared section links when changing language, including in offline help.
    translations.forEach((link, i) => {
      const locale = data.locales[i]
      const section = locale.active || locale.sections?.some((id) => '#' + encodeURIComponent(id) === location.hash)
      link.hash = section ? location.hash : ''
    })
    document.dispatchEvent(new CustomEvent('kd:change', { detail: choices }))
  }
  for (const el of document.querySelectorAll('a[href]')) {
    const href = el.getAttribute('href')
    if (!href || el.closest('.kd-project-list,.kd-mobile-projects')) continue
    if (links.get(href.split(/[?#]/)[0])?.length) el.dataset.choiceLink = href
  }
  refresh(memory())
  addEventListener('popstate', () => refresh(memory()))
  addEventListener('hashchange', () => refresh(memory()))
  for (const [i, el] of [...document.querySelectorAll('.task-list-item-checkbox')].entries()) {
    const key = JSON.stringify([
      'tora.task',
      site.id,
      data.page.locale,
      site.storageEdition,
      data.page.id,
      i,
      el.getAttribute('aria-label'),
    ])
    el.disabled = false
    try {
      el.checked = (localStorage.getItem(key) ?? String(el.checked)) === 'true'
    } catch {}
    el.onchange = () => {
      try {
        localStorage.setItem(key, String(el.checked))
      } catch {}
    }
  }
}
