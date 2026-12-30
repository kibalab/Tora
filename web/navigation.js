// The source of truth is the static nav. Without scripts the same details and
// links work offline. Filtering only changes the visibility of existing rows.
export function initNavigation(data) {
  const rail = document.querySelector('.kd-rail')
  const field = rail?.querySelector('.kd-nav-filter input')
  if (!field) return
  const clear = rail.querySelector('.kd-nav-filter button')
  const tree = rail.querySelector('.kd-tree')
  const status = rail.querySelector('.kd-nav-empty')
  const groups = Array.from(rail.querySelectorAll('.kd-branch'))
  const normalize = (text) => text.normalize('NFC').toLowerCase()
  const pages = Array.from(rail.querySelectorAll('a[data-page-id]'), (link) => {
    const branches = []
    let parent = link.closest('.kd-branch')
    while (parent) {
      branches.unshift(parent)
      parent = parent.parentElement.closest('.kd-branch')
    }
    const path = branches.map((branch) => branch.firstElementChild.textContent)
    const text = normalize([...path, link.textContent, link.dataset.pageId].join(' '))
    return { link, branches, text }
  })
  const key = 'tora:rail:' + JSON.stringify([
    data.site.id, data.site.storageEdition, data.page.locale, data.page.area,
  ])
  let saved
  try {
    saved = JSON.parse(localStorage.getItem(key))
  } catch { /* Storage can be disabled for local files. */ }
  const folded = new Set(Array.isArray(saved) ? saved : [])
  const active = new Set(pages.find((p) => p.link.hasAttribute('aria-current'))?.branches)
  const current = tree.querySelector('[aria-current=page]')
  function revealCurrent() {
    if (!current?.offsetHeight || !tree.clientHeight) return
    const top = current.getBoundingClientRect().top - tree.getBoundingClientRect().top
    if (top < 0 || top + current.offsetHeight > tree.clientHeight) {
      tree.scrollTop += top - (tree.clientHeight - current.offsetHeight) / 2
    }
  }
  requestAnimationFrame(revealCurrent)
  matchMedia('(min-width: 781px)').addEventListener('change', revealCurrent)
  let filtering = false
  for (const group of groups) {
    const id = group.dataset.navKey
    group.open = active.has(group) || !folded.has(id)
    const title = group.firstElementChild
    const toggle = () => {
      group.dataset.toggle = ''
      group.open = !group.open
      if (filtering) return
      active.delete(group)
      if (group.open) folded.delete(id)
      else folded.add(id)
      try { localStorage.setItem(key, JSON.stringify([...folded])) } catch { /* session only */ }
    }
    title.addEventListener('click', (event) => {
      event.preventDefault()
      toggle()
    })
    title.addEventListener('keydown', (event) => {
      if ((event.key === 'ArrowRight' && !group.open) || (event.key === 'ArrowLeft' && group.open)) {
        event.preventDefault()
        toggle()
      }
    })
  }
  function filter() {
    clear.hidden = !field.value
    const terms = normalize(field.value).trim().split(/\s+/).filter(Boolean)
    filtering = terms.length > 0
    const visible = new Set()
    let count = 0
    for (const { link, branches, text } of pages) {
      link.hidden = !terms.every((term) => text.includes(term))
      if (link.hidden) continue
      count++
      for (const branch of branches) visible.add(branch)
    }
    for (const group of groups) {
      delete group.dataset.toggle
      group.hidden = !visible.has(group)
      group.open = filtering ? !group.hidden : active.has(group) || !folded.has(group.dataset.navKey)
    }
    status.hidden = count !== 0
    tree.scrollTop = 0
    if (!filtering) revealCurrent()
  }
  function reset() {
    field.value = ''
    filter()
    field.focus({ preventScroll: true })
  }
  clear.addEventListener('click', reset)
  field.addEventListener('input', (event) => {
    if (!event.isComposing) filter()
  })
  field.addEventListener('compositionend', filter)
  field.addEventListener('keydown', (event) => {
    if (event.isComposing || event.keyCode === 229) return
    if (event.key === 'Escape' && field.value) {
      event.preventDefault()
      reset()
    } else if (event.key === 'Enter' && filtering) {
      event.preventDefault()
      pages.find(({ link, branches }) => !link.hidden && branches.every((b) => b.open))?.link.click()
    }
  })
}
