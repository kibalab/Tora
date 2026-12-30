// The modal keeps its own version. A live reload may update the picker, but
// can never silently rebase a pending edit or a drag onto a different list.
function projectManager({ active, dirty, open, reconcile }) {
  const dialog = $('projects')
  if (hosted) {
    $('project-attach').replaceChildren(icon('folder'), '다시 연결')
    $('project-attach').title = '프로젝트 다시 연결'
  }
  const picker = $('project-picker')
  const list = $('project-list')
  const form = $('project-form')
  const candidates = $('project-candidates')
  const { label, slug, path, template } = form.elements
  const sections = [$('project-browse'), form, $('project-remove')]
  let current, listed, operation, target, busy = false, revision = 0
  let customSlug, customPath

  function selected() {
    return current?.items.find((item) => item.path === active())
  }
  function sync() {
    if (!current) return
    const options = current.items.map((item) => {
      const option = new Option(item.label, item.path)
      option.disabled = item.missing
      return option
    })
    if (!selected()) {
      const orphan = new Option(active() + ' (연결 해제됨)', active())
      orphan.disabled = true
      options.unshift(orphan)
    }
    picker.hidden = options.length < 2
    picker.replaceChildren(...options)
    picker.value = active()
    picker.title = selected()?.label || active()
  }
  picker.onchange = async () => {
    const next = picker.value
    picker.value = active()
    await open(next)
  }
  async function refresh() {
    if (busy) return
    const id = ++revision
    const result = await api('projects', { discover: false })
    if (id !== revision) return
    current = result
    sync()
  }

  function feedback(message = '', error = '', reload = false) {
    $('project-progress').textContent = message
    $('project-error').textContent = error
    $('project-reload').hidden = !reload
    if (error) $('project-feedback').scrollIntoView({ block: 'nearest' })
  }
  function view(section, title) {
    feedback()
    for (const element of sections) element.hidden = element !== section
    $('project-title').textContent = title
    dialog.scrollTop = 0
  }
  function browse(focusPath, action = 'open') {
    view($('project-browse'), '프로젝트 관리')
    list.replaceChildren()
    let focus
    for (const [index, item] of listed.items.entries()) {
      const row = create('li')
      row.dataset.path = item.path
      const controls = create('div')
      controls.className = 'project-controls'
      function button(name, title, glyph, click, disabled = false) {
        const button = create('button')
        button.dataset.action = name
        button.title = title
        button.setAttribute('aria-label', item.label + ' ' + title)
        if (glyph) button.append(icon(glyph))
        button.onclick = click
        button.disabled = disabled
        return button
      }
      const link = button('open', '열기', '', async () => {
        if (current.version !== listed.version) {
          feedback('', '프로젝트가 변경되었습니다. 목록을 다시 불러오세요.', true)
          return
        }
        if (await open(item.path)) dialog.close()
      }, item.missing)
      const heading = create('span')
      heading.append(create('b', item.label))
      if (item.root) heading.append(create('small', '루트'))
      if (item.missing) heading.append(create('small', '연결 확인'))
      if (active() === item.path) link.setAttribute('aria-current', 'true')
      link.append(heading, create('code', item.slug ? '/' + item.slug + '/' : '/'))
      link.title = item.label + ' · ' + (item.path || '/')
      const move = (index, action) => request({ op: 'move', path: item.path, index }, action)
      controls.append(
        button('up', '위로 이동', 'up', () => move(index - 1, 'up'), !index),
        button('down', '아래로 이동', 'down', () => move(index + 1, 'down'), index === listed.items.length - 1),
      )
      if (!item.root) controls.append(
        button('edit', '수정', 'pen', () => edit('update', item)),
        button('remove', '삭제', 'trash', () => confirmRemove(item)),
      )
      if (listed.items.length > 1) draggable(row, index)
      else controls.hidden = true
      row.append(link, controls)
      list.append(row)
      if (item.path === focusPath) {
        const control = row.querySelector('[data-action="' + action + '"]')
        focus = control && !control.disabled ? control : link
      }
    }
    const button = focus || $('project-add')
    button.focus()
  }

  let dragging
  function clearDrag() {
    list.querySelector('[data-drop]')?.removeAttribute('data-drop')
  }
  function draggable(row, index) {
    const grip = create('span')
    grip.className = 'project-grip'
    grip.title = '끌어서 순서 변경'
    grip.draggable = true
    grip.append(icon('grip'))
    row.append(grip)
    grip.ondragstart = (event) => {
      dragging = index
      event.dataTransfer.effectAllowed = 'move'
      event.dataTransfer.setData('text/plain', String(index))
      event.dataTransfer.setDragImage(row, 15, 22)
    }
    grip.ondragend = () => {
      dragging = undefined
      clearDrag()
    }
    row.ondragover = (event) => {
      if (dragging === undefined) return
      event.preventDefault()
      clearDrag()
      if (dragging !== index) row.dataset.drop = dragging < index ? 'after' : 'before'
    }
    row.ondrop = (event) => {
      event.preventDefault()
      clearDrag()
      if (dragging === undefined || dragging === index) return
      const item = listed.items[dragging]
      dragging = undefined
      request({ op: 'move', path: item.path, index })
    }
  }

  function suggest() {
    if (!customSlug) {
      slug.value = operation === 'attach'
        ? path.value.trim().split('/').pop()
        : label.value.trim().toLowerCase().replace(/[^\p{L}\p{N}_-]+/gu, '-').replace(/^-+|-+$/g, '').slice(0, 100)
    }
    if (operation === 'create' && !customPath) path.value = slug.value ? 'projects/' + slug.value : ''
    $('project-address').textContent = (operation === 'update' && slug.value !== target.slug
      ? '주소를 바꾸면 기존 링크가 끊길 수 있습니다. '
      : '위키 주소 ') + '/' + (slug.value.trim() ? slug.value.trim() + '/' : '')
  }
  label.oninput = suggest
  slug.oninput = () => {
    customSlug = true
    suggest()
  }
  path.oninput = () => {
    customPath = true
    suggest()
  }
  candidates.onchange = () => {
    const candidate = listed.candidates.find((item) => item.path === candidates.value)
    path.readOnly = Boolean(candidate)
    path.value = candidate?.path || ''
    label.placeholder = candidate?.label || '기본 이름 사용'
    customSlug = false
    suggest()
  }
  function edit(op, item) {
    operation = op
    target = item
    const adding = op === 'create'
    const attaching = op === 'attach'
    const attachTitle = hosted ? '프로젝트 다시 연결' : '기존 폴더 연결'
    view(form, adding ? '프로젝트 추가' : attaching ? attachTitle : '프로젝트 수정')
    form.reset()
    customPath = customSlug = Boolean(item)
    label.required = adding
    label.value = item?.customLabel || ''
    label.placeholder = item?.title || '지도 플러그인'
    path.value = item?.path || ''
    path.readOnly = Boolean(item)
    slug.value = item?.slug || ''
    template.parentElement.hidden = !adding
    template.replaceChildren(...listed.templates.map((t) => new Option(t.label, t.value)))
    template.value = 'blank'
    candidates.parentElement.hidden = !attaching || !listed.candidates.length
    if (attaching) {
      candidates.replaceChildren(
        ...listed.candidates.map((item) => new Option(item.label + ' · ' + item.path, item.path)),
        new Option('직접 입력', ''),
      )
      candidates.onchange()
    }
    $('project-location').textContent = adding
      ? '위키 폴더 안에 새 프로젝트와 문서를 만듭니다.'
      : attaching
        ? hosted
          ? '이 위키에서 연결을 해제한 프로젝트를 선택하거나 기존 경로를 입력하세요.'
          : '위키 폴더 안에서 docs 폴더가 있는 프로젝트를 선택하세요.'
        : '프로젝트의 원본 폴더는 유지됩니다.'
    form.querySelector('.primary').textContent = adding ? '추가' : attaching ? '연결' : '저장'
    suggest()
    if (attaching) (candidates.parentElement.hidden ? path : candidates).focus()
    else label.focus()
  }
  form.onsubmit = (event) => {
    event.preventDefault()
    const payload = { op: operation, label: label.value.trim(), slug: slug.value.trim(), path: path.value.trim() }
    if (operation === 'create') payload.template = template.value
    request(payload)
  }
  function confirmRemove(item) {
    if (active() === item.path && dirty()) {
      feedback('', '이 프로젝트에 저장하지 않은 초안이 있습니다. 문서를 저장한 뒤 다시 시도하세요.')
      return
    }
    target = item
    const section = $('project-remove')
    view(section, '프로젝트 삭제')
    section.querySelector('strong').textContent = item.label
    if (hosted && !section.querySelector('.archive-note')) {
      const note = create('p', '연결을 해제한 프로젝트는 ZIP 다운로드에 포함되지 않습니다.')
      note.className = 'archive-note'
      section.querySelector('.actions').before(note)
    }
    section.querySelector('code').textContent = item.path
    $('project-keep').focus()
  }
  $('project-remove').querySelector('.primary').onclick = () => request({ op: 'remove', path: target.path })

  async function request(payload, focusAction) {
    if (busy) return
    busy = true
    ++revision
    for (const section of sections) section.inert = true
    $('project-close').disabled = true
    feedback(payload ? '저장 중…' : '불러오는 중…')
    try {
      current = listed = payload
        ? await api('project', { ...payload, version: listed.version })
        : await api('projects', { discover: true })
      sync()
      await reconcile()
    } catch (error) {
      feedback('', error.message, !payload || error.status === 409)
      return
    } finally {
      busy = false
      for (const section of sections) section.inert = false
      $('project-close').disabled = false
    }
    browse(payload?.path, focusAction)
    if (payload) feedback({
      create: '프로젝트를 추가했습니다.',
      attach: '기존 폴더를 연결했습니다.',
      update: '변경사항을 저장했습니다.',
      move: '표시 순서를 저장했습니다.',
      remove: '목록에서 삭제했습니다. 원본 문서는 그대로 남아 있습니다.',
    }[payload.op])
  }
  dialog.oncancel = (event) => {
    if (busy) event.preventDefault()
  }
  $('manage-projects').onclick = () => {
    view(null, '프로젝트 관리')
    dialog.showModal()
    request()
  }
  $('project-reload').onclick = () => request()
  $('project-close').onclick = () => dialog.close()
  $('project-add').onclick = () => edit('create')
  $('project-attach').onclick = () => edit('attach')
  $('project-cancel').onclick = () => browse(target?.path, 'edit')
  $('project-keep').onclick = () => browse(target.path, 'remove')

  return { refresh, selected, sync, items: () => current?.items }
}
