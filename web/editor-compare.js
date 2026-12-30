// The editor's worker and the local service both return the same page IDs,
// source-only paragraph changes and compare-and-save token.
function translationManager({ api, prepare, edit, refresh }) {
  const panel = $('translations')
  const view = $('translation-view')
  const alert = $('translation-alert')
  const names = {
    source: '원문', current: '최신', stale: '수정 필요', unreviewed: '미검토', missing: '누락',
    orphan: '원문 없음', absent: '—', added: '추가', removed: '삭제', changed: '변경', same: '동일',
  }
  const checks = {
    anchors: '섹션 ID', code: '코드 예제', components: '블록 설정', outline: '목차',
    help: '도움말 연결', navigation: '분류와 순서', images: '이미지 경로', invalidAnchors: '잘못된 섹션 ID',
  }
  let data, selection, busy = false, query = '', pendingOnly = false
  function node(tag, cls, text) {
    const el = create(tag, text)
    if (cls) el.className = 'compare-' + cls
    return el
  }
  function button(label, action, primary) {
    const el = create('button', label)
    el.type = 'button'
    el.onclick = () => run(action)
    if (primary) el.className = 'primary'
    return el
  }
  function choice(label, items, selected, change) {
    const select = create('select')
    select.setAttribute('aria-label', label)
    for (const item of items) select.add(new Option(item.label, item.id, false, item.id === selected))
    select.onchange = () => run(() => change(select.value))
    return select
  }
  function heading(title) {
    $('translation-title').textContent = title
    view.replaceChildren()
    panel.scrollTop = 0
  }
  async function run(fn) {
    if (busy) return
    busy = true
    view.inert = true
    view.setAttribute('aria-busy', 'true')
    alert.hidden = true
    try {
      await fn()
    } catch (error) {
      alert.replaceChildren(document.createTextNode(error.message), button('새로 고침', () => load({})))
      alert.hidden = false
      panel.scrollTop = 0
    } finally {
      view.inert = false
      view.removeAttribute('aria-busy')
      busy = false
    }
  }
  async function open(file) {
    if (await edit(file)) panel.close()
    else throw Error('문서를 열 수 없습니다. 저장 상태와 파일을 확인하세요.')
  }
  $('translation-close').onclick = () => { if (!busy) panel.close() }
  panel.oncancel = event => { if (busy) event.preventDefault() }
  $('manage-translations').onclick = () => run(async () => {
    if (!await prepare()) return
    pendingOnly = false
    query = ''
    data = null
    heading('번역 및 버전 관리')
    panel.showModal()
    view.append(node('p', 'info', '문서를 확인하는 중…'))
    await load({})
  })

  async function load(request) {
    data = await api('translations', request)
    selection = { edition: data.edition, locale: data.locale, from: data.from }
    table()
  }
  function addLanguage() {
    heading('번역 언어 추가')
    const form = node('form', 'new')
    const code = create('input'), label = create('input')
    code.placeholder = 'en, ja, zh-Hant'
    code.required = true
    code.maxLength = 48
    label.placeholder = 'English'
    label.maxLength = 48
    code.autocomplete = label.autocomplete = 'off'
    const left = create('label', '언어 코드'), right = create('label', '표시 이름')
    left.append(code)
    right.append(label)
    const actions = node('div', 'actions')
    const submit = create('button', '언어 추가')
    submit.className = 'primary'
    actions.append(button('취소', table), submit)
    form.append(left, right, node('p', 'info', 'tora.yml에 언어를 등록합니다. 번역할 문서는 목록의 누락 표시를 눌러 만들 수 있습니다.'), actions)
    form.onsubmit = event => {
      event.preventDefault()
      run(async () => {
        await api('locale-add', { version: data.version, language: code.value.trim(), label: label.value.trim() })
        refresh()
        await load(selection)
      })
    }
    view.append(form)
  }
  function table() {
    heading('번역 및 버전 관리')
    const versions = Boolean(selection.from)
    const controls = node('div', 'controls')
    const editions = data.editions
    if (editions.length > 1) {
      const mode = (title, active, from) => {
        const el = button(title, () => load({ ...selection, from, locale: undefined }))
        el.setAttribute('aria-pressed', String(active))
        return el
      }
      const other = editions.find(ed => ed.id !== data.edition)
      controls.append(mode('번역', !versions, null), mode('버전 비교', versions, other.id))
      if (versions) {
        controls.append(choice('이전 버전', editions, selection.from, from =>
          load({ ...selection, from, edition: from === selection.edition ? selection.from : selection.edition })))
        controls.append(create('span', '→'))
      }
      controls.append(choice('기준 버전', editions, selection.edition, edition =>
        load({ ...selection, edition, from: edition === selection.from ? selection.edition : selection.from })))
      if (versions && data.locales.length > 1)
        controls.append(choice('비교 언어', data.locales, selection.locale, locale => load({ ...selection, locale })))
    }
    if (!versions) controls.append(button('언어 추가', addLanguage))
    const reload = button('새로 고침', () => load(selection))
    reload.prepend(icon('refresh'))
    controls.append(reload)
    view.append(controls)
    if (!versions && data.columns.length < 2) {
      view.append(node('p', 'info', '번역 언어를 추가하면 원문별로 번역 진행 상황과 변경된 문단을 확인할 수 있습니다.'))
      return
    }
    const tools = node('div', 'tools')
    const search = create('input')
    search.type = 'search'
    search.placeholder = '제목 또는 문서 ID'
    search.setAttribute('aria-label', '비교할 문서 찾기')
    search.value = query
    const check = create('input')
    check.type = 'checkbox'
    check.checked = pendingOnly
    const label = create('label')
    label.append(check, versions ? '변경된 문서만' : '검토할 문서만')
    tools.append(search, label)
    tools.append(node('span', 'info', versions ? data.rows.filter(r => r.status !== 'same').length + '개 문서 변경' : '검토 대기 ' + data.pending + '건'))
    const scroll = node('div', 'scroll')
    const table = create('table')
    const head = table.createTHead().insertRow()
    for (const title of ['문서', ...data.columns.map(o => o.label)]) {
      const th = create('th', title)
      th.scope = 'col'
      head.append(th)
    }
    const rows = table.createTBody()
    function render() {
      const frag = document.createDocumentFragment()
      for (const row of data.rows) {
        if (!(row.title + ' ' + row.id).toLowerCase().includes(query.trim().toLowerCase())) continue
        if (pendingOnly && (versions ? row.status === 'same' :
            !row.cells.some(c => ['stale', 'unreviewed', 'orphan', 'missing'].includes(c.status)))) continue
        const tr = create('tr')
        const title = create('th', row.title)
        title.scope = 'row'
        title.append(create('code', row.id))
        tr.append(title)
        row.cells.forEach((cell, i) => {
          const status = names[cell.status]
          const select = versions ? () => inspect(row, cell) :
            ['source','orphan'].includes(cell.status) ? () => open(cell.file) : () => inspect(row, cell)
          const item = button(status, select)
          item.className = 'compare-pill'
          item.dataset.state = cell.status
          item.disabled = cell.status === 'absent'
          item.setAttribute('aria-label', [row.id, cell.label, status].join(' · '))
          item.title = (cell.issues || []).map(k => checks[k]).join(' · ') || cell.file || status
          if (versions && !i && cell.file) item.onclick = () => run(() => open(cell.file))
          tr.insertCell().append(item)
        })
        frag.append(tr)
      }
      if (!frag.children.length) {
        const message = create('tr')
        const cell = message.insertCell()
        cell.colSpan = data.columns.length + 1
        cell.textContent = '조건에 맞는 문서가 없습니다.'
        frag.append(message)
      }
      rows.replaceChildren(frag)
    }
    search.oninput = () => { query = search.value; render() }
    check.onchange = () => { pendingOnly = check.checked; render() }
    render()
    scroll.append(table)
    view.append(tools, scroll)
  }
  async function inspect(row, cell) {
    const version = Boolean(selection.from)
    const request = { ...selection, id: row.id, lang: cell.lang }
    const result = await api('compare', request)
    heading(row.title)
    const bar = node('div', 'controls')
    bar.append(button('목록으로', table))
    bar.append(node('span', 'info', version ? selection.from + ' → ' + selection.edition : cell.label + ' · ' + names[result.status]))
    bar.append(button('새로 고침', () => inspect(row, cell)))
    view.append(bar)
    const scroll = node('div', 'scroll')
    if (result.issues?.length) scroll.append(node('p','issues','다른 항목 · ' + result.issues.map(k => checks[k]).join(' · ')))
    function pair(a,b,first,second) {
      const pair = node('div','pair')
      for (const [title, content] of [[a,first],[b,second]]) {
        const side = create('div')
        const text = create('pre')
        text.textContent = content ?? '—'
        side.append(create('small',title),text)
        pair.append(side)
      }
      scroll.append(pair)
    }
    if (result.changes?.length) {
      scroll.append(node('h3','caption',version ? '버전 간 변경 문단' : '검토 이후 원문에서 바뀐 문단'))
      for (const change of result.changes) {
        const line = n => n ? ' · '+n+'행' : ''
        pair('이전'+line(change.beforeLine),'현재'+line(change.afterLine),change.before,change.after)
      }
    } else if (version || result.changes) {
      scroll.append(node('p','info', !version && result.status === 'stale'
        ? '원문 문단은 그대로입니다. 번역의 구성이나 연결된 자료가 바뀌었는지 확인하세요.'
        : '변경된 본문 문단이 없습니다.'))
    }
    if (!version) {
      const full = create('details')
      full.append(create('summary','원문과 번역 함께 보기'))
      full.open = !result.changes?.length
      pair('원문',cell.label,result.original,result.translation)
      full.append(scroll.lastChild)
      scroll.append(full)
    }
    const actions = node('div','actions')
    if (result.source) actions.append(button(version ? '이전 버전 열기' : '원문 열기', () => open(result.source)))
    if (result.file) actions.append(button(version ? '현재 버전 열기' : '번역 열기', () => open(result.file)))
    if (!version && result.status === 'missing') {
      actions.append(button('원문 복사해 시작', async () => {
        const created = await api('translate',{ ...request, token: result.token })
        await open(created.file)
      },true))
    } else if (!version && ['stale','unreviewed'].includes(result.status)) {
      actions.append(button('검토 완료', async () => {
        await api('review',{ ...request, token: result.token })
        await load(selection)
      },true))
    }
    view.append(scroll,actions)
  }
}
