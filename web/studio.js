// The same editor and project manager run in both environments. Only
// workspace selection, persistence and archive export are browser-specific.
function mountStudio(openWorkspace) {
  const shelf = $('studio-shelf')
  const creation = $('studio-create')
  const recent = $('studio-recent')
  const resume = $('resume-wiki')
  const error = $('studio-error')
  const progress = $('studio-progress')
  const remove = $('delete-wiki')
  const title = creation.elements.title
  const locale = creation.elements.locale
  const picker = create('button')
  const download = create('button')
  const editorHeader = document.querySelector('body > header')
  const glyphs = {
    blank: 'file',
    plain: 'list',
    web: 'web',
    desktop: 'desktop',
    game: 'game',
    sdk: 'code',
    interactive: 'tune',
  }
  Object.assign(icons, {
    tune: 'M3 6h5m4 0h9M3 12h10m4 0h4M3 18h3m4 0h11M12 6a2 2 0 1 1-4 0 2 2 0 1 1 4 0M17 12a2 2 0 1 1-4 0 2 2 0 1 1 4 0M10 18a2 2 0 1 1-4 0 2 2 0 1 1 4 0',
    web: 'M3 4h18v16H3zM3 9h18M6 6.5h.1m2.9 0h.1',
    desktop: 'M3 4h18v12H3zM8 20h8m-4-4v4',
    game: 'M8 6h8q3 0 4 4l1.5 6q.7 5-3 2l-3-3h-7l-3 3q-3.7 3-3-2L4 10q1-4 4-4zM6 11h4m-2-2v4m7-2h.1m2-2h.1',
  })
  const logo = editorHeader.querySelector('.tora-wordmark')
  $('studio-brand').append(logo ? logo.cloneNode(true) : 'Tora')
  $('visit').hidden = true
  $('refresh').title = '저장본 다시 열기'
  $('refresh').setAttribute('aria-label', '저장본 다시 열기')
  const connection = $('connection')
  connection.textContent = '브라우저 저장'
  connection.setAttribute('role', 'status')
  $('save').title = '브라우저에 자동 저장 · 지금 저장 (Ctrl+S)'
  picker.id = 'choose-wiki'
  picker.setAttribute('aria-label', '내 위키')
  picker.append(icon('folder'), create('span', '내 위키'), icon('down'))
  $('project').before(picker)
  download.id = 'export-wiki'
  download.title = '저장 후 위키와 연결된 프로젝트를 ZIP으로 다운로드'
  download.setAttribute('aria-label', 'ZIP 다운로드')
  download.append(icon('download'), create('span', 'ZIP 다운로드'))
  const exportFeedback = actionFeedback(download, 'download', state => {
    connection.textContent = state === 'busy' ? 'ZIP 준비 중' : state === 'complete' ? 'ZIP 준비됨' : '브라우저 저장'
  })
  $('save').before(download)
  let current = '', busy = false, ready = false, exporting = false

  function update(blocked, hasDoc) {
    picker.disabled = busy || blocked || exporting
    download.disabled = picker.disabled || !hasDoc
  }
  function showShelf() {
    shelf.hidden = false
    $('workspace').hidden = editorHeader.hidden = true
    resume.hidden = !ready
    shelf.scrollTop = 0
    document.title = '내 위키 · Tora'
  }
  function editor() {
    shelf.hidden = true
    $('workspace').hidden = editorHeader.hidden = false
    status()
    source.focus({ preventScroll: true })
  }
  function busyState(value, message = '') {
    busy = value
    creation.inert = recent.inert = resume.disabled = value
    progress.textContent = message
    update(loading || saving, Boolean(doc))
  }
  function templateOptions(templates) {
    const options = []
    for (const [id, [name, , note]] of Object.entries(templates)) {
      const radio = create('input')
      radio.type = 'radio'
      radio.name = 'template'
      radio.value = id
      radio.defaultChecked = id === 'blank'
      const label = create('label')
      label.append(radio, icon(glyphs[id] || 'file'), create('strong', name), create('small', note))
      options.push(label)
    }
    $('studio-templates').replaceChildren(...options)
  }
  function list({ workspaces, templates }) {
    if (!creation.elements.template) templateOptions(templates)
    const rows = workspaces.slice().sort((a, b) => b.updated - a.updated).map((wiki) => {
      const row = create('li')
      const button = create('button')
      const item = create('span')
      const label = templates[wiki.template]?.[0]
      const date = new Date(wiki.updated).toLocaleDateString('ko-KR', { dateStyle: 'medium' })
      item.append(create('strong', wiki.title), create('small', [label, date].filter(Boolean).join(' · ')))
      button.append(icon(glyphs[wiki.template] || 'folder'), item)
      if (wiki.id === current && ready) button.setAttribute('aria-current', 'true')
      button.onclick = () => {
        if (wiki.id === current && ready) editor()
        else switchWiki('open', { id: wiki.id })
      }
      const trash = create('button')
      trash.title = wiki.title + ' 삭제'
      trash.setAttribute('aria-label', trash.title)
      trash.append(icon('trash'))
      trash.onclick = () => {
        if (wiki.id === current && dirty()) {
          error.textContent = '이 위키에 저장하지 않은 초안이 있습니다. 편집기로 돌아가 문서를 저장해 주세요.'
          return
        }
        remove.querySelector('strong').textContent = wiki.title
        $('confirm-delete-wiki').onclick = () => {
          remove.close()
          switchWiki('remove', { id: wiki.id })
        }
        remove.showModal()
      }
      row.append(button, trash)
      return row
    })
    $('wiki-list').replaceChildren(...rows)
    recent.hidden = !rows.length
    creation.hidden = false
  }
  async function activate(state, target) {
    const selected = state.workspaces.find((w) => w.id === state.active)
    if (!selected) throw Error('위키를 찾을 수 없습니다. 목록에서 다시 선택하세요.')
    ready = false
    current = selected.id
    picker.querySelector('span').textContent = selected.title
    picker.title = selected.title + ' · 내 위키'
    await openWorkspace(target)
    ready = true
    creation.reset()
    editor()
  }
  async function switchWiki(action, data) {
    if (busy) return
    busyState(true, action === 'start' ? '위키를 만드는 중…' : '')
    error.textContent = ''
    try {
      const state = await api(action, data)
      if (action === 'remove') {
        if (current === data.id) {
          current = ''
          ready = false
          live.clear()
          clearTimeout(saveTimer)
          clearTimeout(timer)
          seq++
          doc = activeFrame = undefined
          source.value = ''
          $('frames').replaceChildren()
          resume.hidden = true
          history.replaceState(null, '', location.pathname)
        }
        list(state)
      } else await activate(state)
    } catch (e) {
      error.textContent = e.message
      resume.hidden = !ready
      $('studio-retry').hidden = false
    } finally {
      busyState(false)
    }
  }
  async function init(restore = true) {
    if (busy) return
    showShelf()
    recent.hidden = creation.hidden = true
    busyState(true, '위키를 불러오는 중…')
    error.textContent = ''
    $('studio-retry').hidden = true
    try {
      const state = await api('workspaces')
      list(state)
      const previous = history.state
      if (restore && previous?.workspace && state.workspaces.some((w) => w.id === previous.workspace)) {
        await activate(await api('open', { id: previous.workspace }), previous)
      } else if (restore && state.active) {
        await activate(await api('open', { id: state.active }))
      }
    } catch (e) {
      error.textContent = e.message
      $('studio-retry').hidden = false
    } finally {
      busyState(false)
      if (!shelf.hidden) return
      if (ready) resume.focus()
      else if (!creation.hidden && !compact.matches) title.focus({ preventScroll: true })
    }
  }
  $('studio-retry').onclick = () => init(false)
  picker.onclick = async () => {
    if (busy || composing || switching) return
    live.finish()
    if (await flush()) await init(false)
  }
  resume.onclick = editor
  shelf.addEventListener('keydown', (event) => {
    if (event.key === 'Escape' && ready && !busy && !remove.open) editor()
  })
  title.oninput = () => title.setCustomValidity('')
  creation.onsubmit = (event) => {
    event.preventDefault()
    if (!title.value.trim()) {
      title.setCustomValidity('위키 이름을 입력하세요.')
      return title.reportValidity()
    }
    switchWiki('start', {
      template: creation.elements.template.value,
      title: title.value.trim(),
      locale: locale.value,
    })
  }
  download.onclick = async () => {
    if (download.disabled || composing || switching) return
    live.finish()
    exporting = true
    source.readOnly = true
    exportFeedback('busy')
    status()
    let prepared = false
    try {
      if (!await flush()) {
        if (!problem && !conflict) problem = '먼저 문서를 저장해 주세요.'
        return
      }
      const result = await api('export')
      const a = create('a')
      a.href = URL.createObjectURL(new Blob([result.bytes], { type: 'application/zip' }))
      a.download = result.name
      a.click()
      prepared = true
      setTimeout(() => URL.revokeObjectURL(a.href), 60_000)
    } catch (e) {
      problem = e.message
    } finally {
      source.readOnly = false
      live.setMode(document.body.dataset.view === 'live')
      exporting = false
      exportFeedback(prepared ? 'complete' : '')
      status()
    }
  }
  return { init, active: () => current, update }
}
