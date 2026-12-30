(() => {
  const root = document.documentElement
  const get = selector => document.querySelector(selector)
  const all = selector => document.querySelectorAll(selector)
  const home = document.body.dataset.page === 'home'

  // Fragments do not reach the HTTP server. Preserve bookmarked sections of
  // the old guide landing page, including localized roots and query strings.
  function routeFragment() {
    if (home && location.hash && location.hash !== '#main') {
      const guide = new URL(get('header nav a').href)
      guide.search = location.search
      guide.hash = location.hash
      location.replace(guide)
      return
    }
    for (const link of all('.languages a')) link.hash = location.hash
  }
  routeFragment()
  addEventListener('hashchange', routeFragment)

  const theme = get('[data-themes]')
  const modes = all('[data-mode]')
  const apply = mode => {
    if (mode === 'light' || mode === 'dark') root.dataset.theme = mode
    else {
      delete root.dataset.theme
      mode = 'system'
    }
    for (const item of modes) {
      const selected = item.dataset.mode === mode
      item.setAttribute('aria-pressed', selected)
      if (selected) theme.querySelector('summary').replaceChildren(item.querySelector('svg').cloneNode(true))
    }
  }
  function close(menu) {
    menu.open = false
    menu.querySelector('summary').focus({ preventScroll: true })
  }
  apply(root.dataset.theme)
  theme.hidden = false
  for (const item of modes) item.addEventListener('click', () => {
    const mode = item.dataset.mode
    try { localStorage.setItem('tora:theme', mode) } catch {}
    apply(mode)
    close(theme)
  })
  addEventListener('storage', event => {
    if (event.key === 'tora:theme') apply(event.newValue)
  })
  function dismiss(event) {
    for (const menu of all('details[open]')) if (!menu.contains(event.target)) menu.open = false
  }
  document.addEventListener('click', dismiss)
  document.addEventListener('focusin', dismiss)
  document.addEventListener('keydown', event => {
    const menu = get('details[open]')
    if (menu && event.key === 'Escape' && !event.isComposing) close(menu)
  })

  if (!home) return

  function options(key, update) {
    const buttons = all('[data-' + key + ']')
    buttons[0].parentElement.hidden = false
    for (const button of buttons) button.addEventListener('click', () => {
      for (const item of buttons) item.setAttribute('aria-pressed', item === button)
      update(button.dataset[key])
    })
  }

  // Mirror the three builds in the guide and link to that exact selection.
  const example = get('[data-choice-link]')
  const cpu = get('[data-cpu]').parentElement
  const output = get('output code')
  let os = 'windows', arch = 'x64'
  function choose() {
    cpu.hidden = os === 'macos'
    const value = cpu.hidden ? 'universal' : arch
    output.textContent = cpu.hidden ? 'Photo-macOS-universal.dmg' : 'Photo-Windows-' + arch + '.msi'
    example.search = new URLSearchParams({os, cpu: value})
  }
  options('os', value => { os = value; choose() })
  options('cpu', value => { arch = value; choose() })
  choose()

  const copy = get('.copy')
  const label = copy.querySelector('span')
  const commands = get('.commands code')
  let timer
  options('template', value => {
    get('[data-selected]').textContent = value
    label.textContent = ''
  })
  copy.hidden = false
  copy.addEventListener('click', async () => {
    clearTimeout(timer)
    try {
      await navigator.clipboard.writeText(commands.textContent)
      label.textContent = copy.dataset.done
    } catch {
      const range = document.createRange()
      range.selectNodeContents(commands)
      const selection = getSelection()
      selection.removeAllRanges()
      selection.addRange(range)
      label.textContent = copy.dataset.manual
    }
    timer = setTimeout(() => { label.textContent = '' }, 3000)
  })
})()
