const $ = (id) => document.getElementById(id)
const key = document.querySelector('meta[name=editor-key]')?.content
const hosted = Boolean($('studio-shelf'))
let studio
const source = $('source')
const compact = matchMedia('(max-width: 700px)')
const overlay = matchMedia('(max-width: 1023px)')
const icons = {
  languages: 'M2 5h13M8.5 2v3M4 8c2 4 5 6 8 7M12 5c-1 5-4 9-10 12m10 4 5-12 5 12m-8-4h6',
  panel: 'M3 4h18v16H3zM10 4v16M6 8h1m-1 4h1',
  projects: 'M2 7 12 2l10 5-10 5zM2 12l10 5 10-5M2 17l10 5 10-5',
  folder: 'M3 5h6l2 3h10v11H3z',
  up: 'm6 15 6-6 6 6',
  down: 'm6 9 6 6 6-6',
  close: 'M6 6l12 12M6 18 18 6',
  trash: 'M3 6h18M5 6l1 15h12l1-15M9 6V3h6v3M10 10v7M14 10v7',
  grip: 'M9 5v1m0 6v1m0 6v1M15 5v1m0 6v1m0 6v1',
  pen: 'm14 5 5 5M4 15l12-12 5 5L9 20l-6 1z',
  live: 'M12 4H5a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2h13a2 2 0 0 0 2-2v-7M17 3l4 4-10 10-5 1 1-5zM14 6l4 4',
  download: 'M12 3v12m-5-5 5 5 5-5M4 15v5h16v-5',
  split: 'M3 4h18v16H3zM12 4v16',
  sync: 'M8 5v14M4 9l4-4 4 4M16 5v14m-4-4 4 4 4-4',
  eye: 'M2 12S6 5 12 5s10 7 10 7-4 7-10 7S2 12 2 12ZM15 12a3 3 0 1 1-6 0 3 3 0 0 1 6 0Z',
  external: 'M14 4h6v6M20 4 10 14M10 5H4v15h15v-6',
  save: 'M4 3h12l4 4v14H4zM8 3v7h8V3M8 21v-7h8v7',
  busy: 'M12 3a9 9 0 1 1-9 9',
  complete: 'm4 12 5 5L20 6',
  plus: 'M12 4v16M4 12h16',
  search: 'M16 10a6 6 0 1 1-12 0 6 6 0 0 1 12 0ZM15 15l6 6',
  file: 'M5 3h9l5 5v13H5zM14 3v6h5M9 13h6M9 17h4',
  refresh: 'M20 9a8 8 0 1 0 0 6M20 4v5h-5',
  phone: 'M7 2h10a1 1 0 0 1 1 1v18a1 1 0 0 1-1 1H7a1 1 0 0 1-1-1V3a1 1 0 0 1 1-1ZM11 18h2',
  heading: 'M3 5v14M14 5v14M3 12h11M17 14a2 2 0 1 1 4 1l-4 5h5',
  bold: 'M6 4h8a4 4 0 0 1 0 8H6zM6 12h9a4 4 0 0 1 0 8H6Z',
  italic: 'M10 4h10M4 20h10M15 4 9 20',
  code: 'm8 6-6 6 6 6m8-12 6 6-6 6M14 4l-4 16',
  link: 'm10 14 4-4m-5 1-2 2a4 4 0 1 0 5 5l2-2m-4-8 2-2a4 4 0 1 1 5 5l-2 2',
  list: 'M4 6h1m4 0h11M4 12h1m4 0h11M4 18h1m4 0h11',
  table: 'M3 4h18v16H3zM3 9h18M3 14h18M10 9v11',
  diagram: 'M8 3h8v5H8zM3 16h6v5H3zM15 16h6v5h-6zM12 8v4M6 16v-4h12v4',
}
function icon(name) {
  const ns = 'http://www.w3.org/2000/svg'
  const svg = document.createElementNS(ns, 'svg'),
    path = document.createElementNS(ns, 'path')
  for (const [k, v] of Object.entries({
    width: 17,
    height: 17,
    viewBox: '0 0 24 24',
    fill: 'none',
    stroke: 'currentColor',
    'stroke-width': name === 'bold' ? 2.5 : 1.7,
    'stroke-linejoin': 'round',
    'stroke-linecap': 'round',
    'aria-hidden': true,
  }))
    svg.setAttribute(k, v)
  path.setAttribute('d', icons[name])
  svg.append(path)
  return svg
}
for (const el of document.querySelectorAll('[data-icon]')) el.prepend(icon(el.dataset.icon))
// Keep the button's size and accessible name stable, including icon-only layouts.
function actionFeedback(button, idle, announce) {
  let reset
  return function show(state = '') {
    clearTimeout(reset)
    if (state === 'busy') button.setAttribute('aria-busy', 'true')
    else button.removeAttribute('aria-busy')
    button.toggleAttribute('data-complete', state === 'complete')
    button.querySelector('path').setAttribute('d', icons[state || idle])
    announce?.(state)
    if (state === 'complete') reset = setTimeout(show, 1800)
  }
}
const saveFeedback = actionFeedback($('save'), 'save')
const create = (tag, label) => {
  const n = document.createElement(tag)
  if (label) n.textContent = label
  return n
}
async function api(action, data = {}) {
  // A hosted editor never falls through to the desktop / local HTTP API.
  if (hosted) {
    if (!window.toraStudio) throw Error('편집기를 불러오지 못했습니다. 페이지를 새로 열어 주세요.')
    return window.toraStudio.api(action, data)
  }
  const response = await fetch('api', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json', 'X-Tora-Editor': key },
    body: JSON.stringify({ action, ...data }),
  })
  if (response.status === 403)
    throw Error('편집 서버가 변경되었습니다. 초안을 복사하고 페이지를 새로 여세요.')
  const result = await response.json()
  if (!response.ok) throw Object.assign(Error(result.error), { status: response.status })
  return result
}

let project = '',
  folder = '',
  previewPath = '',
  files = [],
  doc,
  loading = false,
  saving = false,
  switching = false,
  composing = false,
  saveTask,
  saveTimer,
  conflict = '',
  problem = '',
  previewError = '',
  seq = 0,
  timer,
  activeFrame
const dirty = () => doc && source.value !== doc.text
const projects = projectManager({
  active: () => project,
  dirty,
  open: (path) => openDoc(undefined, { project: path }),
  reconcile,
})
const detached = () => Boolean(project && (!projects.selected() || projects.selected().missing))
const fileApi = (action, data) => api(action, { project, ...data })
translationManager({
  api: fileApi,
  async prepare() {
    live.finish()
    return await flush() && !detached() && !conflict
  },
  async edit(file) {
    catalog(await fileApi('list'))
    return openDoc(file)
  },
  refresh: () => schedule(0),
})
const live = liveEditor({
  source, changed, composition, position, save, link,
  invalidate() {
    clearTimeout(timer)
    seq++
    $('activity').textContent = ''
  },
  render: () => schedule(0),
})
function notices() {
  const generated = dirty() && doc.text.startsWith('---\n# Generated by tora api ')
  const text =
    (detached() ? '프로젝트 연결이 해제되었습니다. 기존 폴더를 다시 연결하거나 초안을 복사하세요.' : '') ||
    conflict ||
    problem ||
    previewError ||
    (generated ? '자동 생성한 문서입니다. 직접 수정해 저장하면 다음부터 자동 갱신되지 않습니다.' : '')
  $('notice').hidden = !text
  $('notice').querySelector('span').textContent = text
  $('copy').hidden = !(text && dirty())
}
function position() {
  const value = source.value.slice(0, source.selectionStart)
  $('position').textContent = `${value.split('\n').length}행 ${value.length - value.lastIndexOf('\n')}열`
}
function status() {
  const changed = dirty()
  document.body.classList.toggle('changed', Boolean(changed))
  $('save').disabled = !changed || saving || loading || composing || Boolean(conflict) || detached()
  $('add').disabled = loading || saving || detached()
  $('manage-translations').disabled = loading || saving || composing || detached() || Boolean(conflict)
  $('project-picker').disabled = $('manage-projects').disabled = loading || saving
  if ((changed || loading || !doc) && $('save').hasAttribute('data-complete')) saveFeedback()
  const label = loading
    ? '여는 중'
    : saving
      ? '저장 중'
      : detached()
        ? '연결 해제됨'
        : conflict
          ? '외부 변경'
          : changed
            ? '수정됨'
            : doc
              ? '저장됨'
              : ''
  for (const state of [$('state'), $('live-state')]) {
    if (state.textContent !== label) state.textContent = label
  }
  $('count').textContent = source.value.length.toLocaleString() + '자'
  const name = project ? ' · ' + (projects.selected()?.label || project) : ''
  document.title = (changed ? '• ' : '') + (doc?.file || '문서 편집') + name + ' · Tora'
  studio?.update(loading || saving, Boolean(doc))
  position()
  notices()
}
function sidebar(visible) {
  const drawer = visible && overlay.matches
  $('library').hidden = $('library').inert = !visible
  $('toggle').setAttribute('aria-expanded', visible)
  $('shade').hidden = !drawer
  document.querySelector('main').inert = drawer
  if (visible) revealCurrentFile()
}
function mode(view) {
  live.setMode(view === 'live')
  document.body.dataset.view = view
  for (const button of $('views').children) button.setAttribute('aria-pressed', button.dataset.view === view)
  if (overlay.matches) sidebar(false)
  if (view === 'split') requestAnimationFrame(followSource)
}
$('toggle').onclick = () => sidebar($('library').hidden)
$('shade').onclick = () => sidebar(false)
for (const btn of $('views').children) btn.onclick = () => mode(btn.dataset.view)
compact.onchange = () => {
  if (['write', 'split'].includes(document.body.dataset.view)) mode(compact.matches ? 'write' : 'split')
}
overlay.onchange = () => sidebar(!overlay.matches)
sidebar(!overlay.matches)
mode(compact.matches ? 'write' : 'split')
$('phone').onclick = () => $('phone').setAttribute('aria-pressed', $('frames').classList.toggle('mobile'))

// Let readers inspect the preview freely. Only scrolling the source moves the other pane.
function followSource() {
  if (!activeFrame || document.body.dataset.view !== 'split' || $('sync').ariaPressed !== 'true') return
  const extent = source.scrollHeight - source.clientHeight
  const page = activeFrame.contentDocument?.scrollingElement
  if (!page || extent <= 0) return
  page.scrollTop = (source.scrollTop / extent) * (page.scrollHeight - page.clientHeight)
}
source.addEventListener('scroll', followSource)
$('sync').onclick = () => {
  $('sync').ariaPressed = String($('sync').ariaPressed !== 'true')
  followSource()
}

let fileView
function revealCurrentFile() {
  requestAnimationFrame(() => $('files').querySelector('[aria-current]')?.scrollIntoView({block: 'nearest'}))
}
function drawFiles() {
  const terms = $('filter').value.trim().normalize('NFC').toLowerCase().split(/\s+/).filter(Boolean)
  const nav = $('files')
  const key = 'tora:editor:folders:' + JSON.stringify([hosted ? studio.active() : folder, project])
  if (fileView?.key !== key) {
    let stored
    try { stored = JSON.parse(localStorage.getItem(key)) } catch { /* offline or restricted storage */ }
    fileView = { key, folded: new Set(Array.isArray(stored) ? stored : []), revealed: new Set() }
  }
  const view = fileView
  const changed = view.active !== doc?.file
  if (changed) {
    view.active = doc?.file
    view.revealed.clear()
    let path = view.active
    while (path?.includes('/')) {
      path = path.slice(0, path.lastIndexOf('/'))
      view.revealed.add(path)
    }
  }
  const directories = new Map()
  const tree = document.createDocumentFragment()
  for (const name of files) {
    const normalized = name.normalize('NFC').toLowerCase()
    if (!terms.every((term) => normalized.includes(term))) continue
    const parts = name.split('/')
    const base = parts.pop()
    let parent = tree
    let path = ''
    for (const [depth, part] of parts.entries()) {
      path = path ? path + '/' + part : part
      const id = path
      if (!directories.has(id)) {
        const branch = create('details')
        const title = create('summary')
        title.title = id
        title.style.setProperty('--level', Math.min(6, depth))
        title.append(create('span', part), icon('down'))
        branch.open = Boolean(terms.length) || view.revealed.has(id) || !view.folded.has(id)
        title.onclick = (event) => {
          event.preventDefault()
          branch.open = !branch.open
          if (terms.length) return
          view.revealed.delete(id)
          if (branch.open) view.folded.delete(id)
          else view.folded.add(id)
          try { localStorage.setItem(key, JSON.stringify([...view.folded])) } catch { /* session only */ }
        }
        branch.append(title)
        parent.append(branch)
        directories.set(id, branch)
      }
      parent = directories.get(id)
    }
    const button = create('button')
    button.append(icon('file'), create('span', base))
    button.style.setProperty('--level', Math.max(0, Math.min(6, parts.length - 1)))
    button.title = name
    if (name === view.active) button.setAttribute('aria-current', 'page')
    button.onclick = () => openDoc(name)
    parent.append(button)
  }
  nav.replaceChildren(tree)
  if (!nav.children.length)
    nav.append(create('p', terms.length ? '일치하는 파일이 없습니다.' : '새 문서를 만들어 주세요.'))
  if (changed && !$('library').hidden) revealCurrentFile()
}
function projectIdentity() {
  const item = projects.selected()
  const title = projects.items()?.length > 1 && item ? item.label : folder
  $('project').textContent = title
  $('project').title = title
  $('project').hidden = hosted ? !project : /^(tora|toramaki)$/i.test(title.trim())
  if (!hosted) {
    $('visit').href = '/' + (item?.slug ? item.slug + '/' : '') + previewPath
    $('visit').hidden = Boolean(detached())
  }
}
async function reconcile() {
  if (detached()) {
    clearTimeout(timer)
    seq++
    $('activity').textContent = ''
    // These forms refer to the active project at the time they opened.
    $('new').close()
    $('link').close()
    if (!dirty() && !loading && !saving) await openDoc(undefined, { project: '' })
  }
  projectIdentity()
  status()
}
function catalog(data) {
  files = data.files.sort((a, b) => {
    const dir = (s) => s.slice(0, s.lastIndexOf('/'))
    return (
      dir(a).localeCompare(dir(b)) ||
      Number(b.endsWith('/index.md')) - Number(a.endsWith('/index.md')) ||
      a.localeCompare(b)
    )
  })
  folder = data.project
  projectIdentity()
  drawFiles()
}
$('filter').oninput = () => {
  drawFiles()
  $('files').scrollTop = 0
}
$('filter').onkeydown = (event) => {
  if (event.isComposing || event.keyCode === 229) return
  if (event.key === 'Enter' && $('filter').value.trim())
    Array.from($('files').querySelectorAll('button'))
      .find((button) => !button.closest('details:not([open])'))?.click()
}
const discard = () => !dirty() || confirm('저장하지 않은 변경사항을 버리고 문서를 여시겠어요?')
const home = (names) => ['docs/index.md', 'docs/index.mdx'].find((name) => names.includes(name)) || names[0]
async function openDoc(file, { force = false, anchor = '', project: nextProject = project } = {}) {
  if (loading || switching || source.readOnly || composing) return false
  if (!force && nextProject === project && doc && (!file || doc.file === file)) {
    if (overlay.matches) sidebar(false)
    return true
  }
  switching = true
  try {
    live.finish()
    if (force || detached() || conflict) {
      if (saving) await saveTask
      if (!discard()) return false
    } else if (!await flush()) return false
  } finally {
    switching = false
  }
  clearTimeout(saveTimer)
  loading = true
  source.disabled = true
  status()
  try {
    // Commit the new project, file and editor buffer together. A failed
    // switch must never leave the old text bound to a new file path.
    const data = !doc || nextProject !== project ? await api('list', { project: nextProject }) : null
    if (data && !data.files.includes(file)) file = home(data.files)
    const next = file ? await api('read', { file, project: nextProject }) : undefined
    project = nextProject
    doc = next
    live.clear()
    previewPath = ''
    if (data) {
      $('filter').value = ''
      projects.sync()
      catalog(data)
    }
    conflict = problem = previewError = ''
    $('path').textContent = file || 'Markdown'
    $('path').title = file || ''
    source.value = doc?.text || ''
    source.setSelectionRange(0, 0)
    source.scrollTop = 0
    clearTimeout(timer)
    seq++
    $('activity').textContent = ''
    $('frames').replaceChildren()
    activeFrame = null
    if (hosted) {
      // Local workspace names and file paths do not belong in server logs.
      history.replaceState({ workspace: studio.active(), project, file }, '', location.pathname)
    } else {
      const query = new URLSearchParams()
      if (project) query.set('project', project)
      if (file) query.set('file', file)
      history.replaceState(null, '', location.pathname + (query.size ? '?' + query : ''))
    }
    if (overlay.matches) sidebar(false)
    drawFiles()
    if (doc) schedule(0, anchor)
    return true
  } catch (e) {
    problem = e.message
    return false
  } finally {
    loading = false
    source.disabled = !doc
    status()
  }
}
$('refresh').onclick = $('live-refresh').onclick = () => openDoc(doc?.file, { force: true })

function queueSave() {
  clearTimeout(saveTimer)
  if (dirty() && !composing && !conflict && !detached()) saveTimer = setTimeout(save, 750)
}
function composition(active) {
  composing = active
  status()
  queueSave()
}
function changed() {
  problem = ''
  status()
  queueSave()
}
// Only one revision may be in flight. Keep the saved snapshot separate from
// the live buffer so that typing (or undo) during a write remains dirty.
function save() {
  if (saving) return saveTask
  if (!dirty() || loading || composing || conflict || detached()) return
  clearTimeout(saveTimer)
  const text = source.value
  const writing = doc
  saving = true
  saveFeedback('busy')
  status()
  saveTask = fileApi('save', { file: writing.file, text, version: writing.version })
    .then(result => {
      if (doc !== writing) return
      doc = { ...result, text }
      problem = ''
      if (dirty()) queueSave()
    })
    .catch(e => {
      if (doc !== writing) return
      if (e.status === 409) conflict = e.message
      else problem = e.message
    })
    .finally(() => {
      saving = false
      saveFeedback(!dirty() && !problem && !conflict ? 'complete' : '')
      status()
    })
  return saveTask
}
async function flush() {
  if (saving) await saveTask
  if (dirty()) await save()
  return !dirty() && !saving && !composing
}
$('save').onclick = save
$('copy').onclick = async () => {
  try {
    await navigator.clipboard.writeText(source.value)
    $('copy').textContent = '복사됨'
    setTimeout(() => ($('copy').textContent = '초안 복사'), 1400)
  } catch {
    mode('write')
    source.focus()
    source.select()
  }
}

function followLink(event, data) {
  const link = event.target.closest?.('a')
  if (!link) return
  const raw = link.getAttribute('href')
  if (!raw) return
  if (raw.startsWith('#')) {
    // Hosted srcdoc frames use a virtual base URL. Native fragment links
    // must stay inside the current frame instead of fetching that path.
    if (hosted) {
      event.preventDefault()
      const article = activeFrame.contentDocument
      if (raw === '#') activeFrame.contentWindow.scrollTo(0, 0)
      else article.getElementById(decodeURIComponent(raw.slice(1)))?.scrollIntoView()
    }
    return
  }
  event.preventDefault()
  const url = new URL(link.href)
  if (url.origin === location.origin && url.pathname.startsWith(data.prefix)) {
    const name = decodeURIComponent(url.pathname.slice(data.prefix.length)).replace(/(^|\/)$/, '$1index.html')
    const file = data.pages[name]
    if (file && file === doc.file && url.hash)
      activeFrame.contentDocument.getElementById(decodeURIComponent(url.hash.slice(1)))?.scrollIntoView()
    else if (file) openDoc(file, { anchor: url.hash })
  } else if (['https:', 'http:'].includes(url.protocol))
    window.open(url.href, '_blank', 'noopener,noreferrer')
}
function schedule(delay = 230, anchor = '') {
  if (!doc || detached() || live.editing() || composing) return
  const token = ++seq
  const text = source.value
  clearTimeout(timer)
  $('activity').textContent = '갱신 중'
  timer = setTimeout(async () => {
    try {
      const data = await fileApi('preview', { file: doc.file, text })
      if (token !== seq) return
      const frame = create('iframe')
      frame.title = '문서 미리보기'
      frame.className = 'loading'
      frame.onload = () => {
        if (token !== seq) {
          frame.remove()
          return
        }
        const article = frame.contentDocument
        if (!article?.getElementById('kd-content')) {
          frame.remove()
          previewError = '미리보기를 다시 열어 주세요.'
          $('activity').textContent = '연결 확인'
          notices()
          return
        }
        const top = activeFrame?.contentWindow.scrollY || 0
        article.addEventListener('click', (event) => followLink(event, data))
        article.addEventListener('keydown', shortcuts)
        activeFrame?.remove()
        activeFrame = frame
        frame.className = ''
        live.attach(frame, text, data.live || [])
        if (anchor) article.getElementById(decodeURIComponent(anchor.slice(1)))?.scrollIntoView()
        else {
          frame.contentWindow.scrollTo(0, top)
          if (source.scrollTop > 0) followSource()
        }
        previewPath = data.path
        projectIdentity()
        $('activity').textContent = ''
        previewError = ''
        notices()
      }
      if (hosted) frame.srcdoc = data.html
      else frame.src = data.prefix + data.path
      $('frames').append(frame)
    } catch (error) {
      if (token !== seq) return
      $('activity').textContent = '수정 필요'
      previewError = error.message
      notices()
    }
  }, delay)
}
source.oninput = () => {
  live.clear()
  changed()
  schedule()
}
source.addEventListener('compositionstart', () => composition(true))
source.addEventListener('compositionend', () => {
  composition(false)
  schedule()
})
source.onselect = position
source.onkeyup = position
source.onclick = position
window.onbeforeunload = (event) => {
  if (dirty() || saving) {
    event.preventDefault()
    event.returnValue = true
  }
}

function selection() {
  return source.value.slice(source.selectionStart, source.selectionEnd)
}
function insert(value, offset = 0, count = value.length) {
  if (source.disabled || source.readOnly) return
  source.focus()
  const start = source.selectionStart
  // Use the native editing transaction where available to retain Ctrl+Z.
  if (!document.execCommand?.('insertText', false, value)) {
    source.setRangeText(value, source.selectionStart, source.selectionEnd, 'end')
    source.dispatchEvent(new Event('input'))
  }
  source.setSelectionRange(start + offset, start + offset + count)
}
function wrap(left, label, right = left) {
  const text = selection() || label
  insert(left + text + right, left.length, text.length)
}
function block(text) {
  const before = source.value.slice(0, source.selectionStart)
  const prefix = before && !before.endsWith('\n\n') ? (before.endsWith('\n') ? '\n' : '\n\n') : ''
  insert(prefix + text + '\n\n', prefix.length + text.length + 2, 0)
}
function link(text = selection(), replace = insert) {
  const form = $('link').querySelector('form')
  form.elements.label.value = text
  form.elements.url.value = ''
  const from = doc.file.split('/').slice(0, -1)
  $('targets').replaceChildren(
    ...files
      .filter((f) => f !== doc.file)
      .map((f) => {
        const to = f.split('/')
        let i = 0
        while (i < from.length && from[i] === to[i]) i++
        const value =
          ('../'.repeat(from.length - i) || './') +
          to
            .slice(i)
            .map((s) => s.replaceAll(' ', '%20'))
            .join('/')
        return new Option(f, value)
      }),
  )
  form.onsubmit = (event) => {
    event.preventDefault()
    const { label, url } = form.elements
    $('link').close()
    replace('[' + label.value + '](' + url.value + ')')
  }
  $('link').onclose = () => { form.onsubmit = null }
  $('link').showModal()
}
const tools = [
  ['heading', '소제목', () => wrap('## ', '소제목', '')],
  ['bold', '굵게 (Ctrl+B)', () => wrap('**', '강조')],
  ['italic', '기울임 (Ctrl+I)', () => wrap('*', '기울임')],
  null,
  ['link', '링크 삽입 (Ctrl+K)', link],
  ['list', '목록', () => wrap('- ', '항목', '')],
  ['table', '표', () => block('| 이름 | 설명 |\n| --- | --- |\n| 항목 | 내용 |')],
  null,
  ['code', '코드 블록', () => block('```text\n' + (selection() || '예제') + '\n```')],
  ['diagram', 'Mermaid 흐름도', () => block('```mermaid\nflowchart LR\n  A[시작] --> B[완료]\n```')],
]
for (const [index, item] of tools.entries()) {
  if (!item) continue
  const [name, title, action] = item
  const button = create('button')
  if (tools[index - 1] === null) button.classList.add('group-start')
  button.append(icon(name))
  button.setAttribute('aria-label', title)
  button.title = title
  button.onclick = () => {
    if (!source.disabled) action()
  }
  $('tools').append(button)
}
function shortcuts(e) {
  if (document.querySelector('dialog[open]') || (hosted && !$('studio-shelf').hidden)) return
  if (e.key === 'F2' && !e.isComposing && live.focus()) e.preventDefault()
  if (e.key === 'Escape' && overlay.matches && !$('library').hidden) {
    sidebar(false)
    $('toggle').focus()
  }
  if (!(e.ctrlKey || e.metaKey) || e.altKey || e.isComposing) return
  const key = e.key.toLowerCase()
  if (key === 's') {
    e.preventDefault()
    save()
  }
  if (['z', 'y'].includes(key) && !e.target.matches?.('input,textarea') && live.history(key === 'z' && !e.shiftKey))
    e.preventDefault()
  if (e.target !== source) return
  const action = { b: tools[1][2], i: tools[2][2], k: link }[key]
  if (action) {
    e.preventDefault()
    action()
  }
}
document.addEventListener('keydown', shortcuts)
for (const cancel of document.querySelectorAll('[data-cancel]'))
  cancel.onclick = () => cancel.closest('dialog').close()
const form = $('new').querySelector('form')
$('add').onclick = () => {
  form.reset()
  form.elements.name.value = (doc?.file || 'docs/index.md').replace(/[^/]+$/, '')
  if (hosted) {
    const prefix = form.elements.name.value
    let manual = false
    form.elements.name.oninput = () => { manual = Boolean(form.elements.name.value.trim()) }
    form.elements.title.oninput = () => {
      if (manual) return
      const slug = form.elements.title.value.trim().toLowerCase()
        .replace(/[^\p{L}\p{N}_-]+/gu, '-').replace(/^-+|-+$/g, '')
      form.elements.name.value = prefix + (slug ? slug + '.md' : '')
    }
  }
  form.querySelector('p').textContent = ''
  $('new').showModal()
}
form.onsubmit = async (e) => {
  e.preventDefault()
  const target = project
  const file = form.elements.name.value.trim(),
    title = form.elements.title.value.trim()
  if (!title) return
  const submit = form.querySelector('.primary')
  submit.disabled = true
  try {
    await fileApi('create', { file, text: '# ' + title + '\n' })
    if (target !== project) return
    const data = await fileApi('list')
    if (target !== project) return
    $('new').close()
    $('filter').value = ''
    catalog(data)
    await openDoc(file)
  } catch (err) {
    form.querySelector('p').textContent = err.message
  } finally {
    submit.disabled = false
  }
}

function split(n) {
  const value = Math.max(25, Math.min(75, Math.round(n)))
  $('panes').style.setProperty('--split', value + '%')
  $('divider').setAttribute('aria-valuenow', value)
}
$('divider').onpointerdown = (e) => {
  document.body.classList.add('drag')
  $('divider').setPointerCapture(e.pointerId)
}
$('divider').onpointermove = (e) => {
  if (!$('divider').hasPointerCapture(e.pointerId)) return
  const rect = $('panes').getBoundingClientRect()
  split(((e.clientX - rect.x) / rect.width) * 100)
}
$('divider').onlostpointercapture = () => document.body.classList.remove('drag')
$('divider').ondblclick = () => split(50)
$('divider').onkeydown = (e) => {
  if (['ArrowRight', 'ArrowLeft'].includes(e.key)) {
    e.preventDefault()
    split(+$('divider').getAttribute('aria-valuenow') + (e.key === 'ArrowRight' ? 5 : -5))
  }
}
async function openWorkspace(target = {}) {
  clearTimeout(timer)
  clearTimeout(saveTimer)
  live.clear()
  seq++
  project = folder = previewPath = conflict = problem = previewError = ''
  doc = activeFrame = undefined
  files = []
  source.value = ''
  source.disabled = true
  $('frames').replaceChildren()
  $('files').replaceChildren()
  $('path').textContent = 'Markdown'
  $('activity').textContent = ''
  $('filter').value = ''
  await projects.refresh()
  const item = projects.items()?.find((item) => item.path === target.project && !item.missing)
  if (!await openDoc(item ? target.file : undefined, { project: item?.path || '' }))
    throw Error(problem || '문서를 열 수 없습니다.')
  mode(compact.matches ? 'write' : 'split')
}

async function start() {
  if (hosted) {
    studio = mountStudio(openWorkspace)
    await studio.init()
    return
  }
  try {
    await projects.refresh()
    const query = new URL(location.href).searchParams
    const requested = query.get('project')
    const item = projects.items()?.find((item) => item.path === requested && !item.missing)
    if (requested && !item) {
      await openDoc()
      problem = '연결된 프로젝트를 찾을 수 없어 루트의 첫 문서를 열었습니다.'
      status()
    } else await openDoc(query.get('file'), { project: item?.path || '' })
  } catch (error) {
    problem = error.message
    status()
  }
  const changes = new EventSource('events')
  changes.onerror = () => {
    $('connection').textContent = '재연결 중'
    $('connection').className = 'off'
  }
  changes.onmessage = async () => {
    $('connection').textContent = '원본 자동 저장'
    $('connection').className = ''
    if (saving || loading || switching || source.readOnly) return
    const active = doc
    const changed = () => active !== doc || saving || loading || switching || source.readOnly
    try {
      await projects.refresh()
      if (changed()) return
      await reconcile()
      if (changed() || detached()) return
      const data = await fileApi('list')
      if (changed()) return
      catalog(data)
      if (!doc) {
        if (files.length) await openDoc(home(files))
        return
      }
      const newest = await fileApi('read', { file: active.file })
      if (changed()) return
      if (newest.version !== doc.version) {
        if (!dirty()) await openDoc(doc.file, { force: true })
        else {
          conflict = '파일이 외부에서 변경되었습니다. 초안을 복사한 뒤 다시 불러오세요.'
          status()
        }
      } else schedule()
    } catch (error) {
      if (changed()) return
      problem = error.message
      status()
    }
  }
}
start()
