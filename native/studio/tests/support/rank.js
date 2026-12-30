// Executed by search.rs against the same ranking module as the offline reader.
const assert = {
  equal(actual, expected, where = '') {
    if (actual !== expected) throw new Error(where + ' expected ' + expected + ', got ' + actual)
  },
  deepEqual(actual, expected) {
    this.equal(JSON.stringify(actual), JSON.stringify(expected))
  }
}
function test(name, run) {
  try { run() } catch (error) { throw Error(name + ' · ' + error) }
}

const page = (id, title, rest = {}) => ({ id, title, url: '../' + id + '/index.html', ...rest })

test('opening search lists one compact navigation entry per visible page in author order', () => {
  const index = [
    page('z', 'Install', {
      section: 'cli',
      group: 'Setup',
      kind: 'command',
      label: 'Command line',
      description: 'Long intro',
      body: 'Install locally',
      code: 'install',
      when: { os: ['linux', 'macos'] },
    }),
    page('z', 'Install', { section: 'gui', group: 'Setup', when: { os: 'linux' } }),
    page('x', 'Other', { when: { os: 'windows' } }),
    page('a', 'Usage', { section: 'args', group: 'Reference' }),
  ]
  const search = createSearch(index)
  const options = { choices: { os: 'linux' } }
  const rows = search('  ', options).groups
  assert.deepEqual(
    rows.map((group) => group.length),
    [1, 1],
  )
  assert.deepEqual(
    rows.map(([hit]) => hit.row.id),
    ['z', 'a'],
  )
  assert.deepEqual(
    rows.map(([hit]) => hit.row.group),
    ['Setup', 'Reference'],
  )
  assert.equal(resultURL(rows[0][0].row), '../z/index.html')
  assert.equal(rows[0][0].row.description, undefined)
  assert.equal(rows[0][0].row.code, undefined)
  assert.equal(search('install', options).groups[0][0].row.code, 'install')
  assert.deepEqual(
    search('', { choices: { os: 'windows' } }).groups.map(([hit]) => hit.row.id),
    ['x', 'a'],
  )
})

test('Korean spacing, initial sounds and aliases resolve only within the current site', () => {
  const entries = [page('accounts', '서비스 계정', { aliases: ['작업용 사용자'] })]
  const search = createSearch(entries, [['서비스 계정', 'service account']])
  for (const query of ['서비스계정', '서비스 계정', 'ㅅㅂㅅㄱㅈ', 'Service Account', '작업용사용자']) {
    assert.equal(search(query).groups[0][0].row.id, 'accounts', query)
  }
  assert.equal(createSearch(entries)('service account').groups.length, 0)
})

test('literal symbols outrank full titles, headings, code, prose and aliases', () => {
  const names = [
    'C',
    'C#',
    'C++',
    '/home',
    '--home',
    'stargate.home',
    'cooldown-seconds',
    'Ctrl+,',
    'openProject',
  ]
  const rows = names.flatMap((name) => [
    page('alias-' + name, 'Reference', { aliases: [name] }),
    page('body-' + name, 'Reference', { body: name }),
    page('code-' + name, 'Reference', { code: name }),
    page('head-' + name, 'Reference', { label: name }),
    page('title-' + name, name),
    page('symbol-' + name, 'Reference', { symbols: [{ name, kind: 'command' }] }),
  ])
  const search = createSearch(rows)
  for (const query of names) {
    const result = search(query).groups.map(([hit]) => hit.row.id)
    assert.deepEqual(
      result,
      ['symbol', 'title', 'head', 'code', 'body', 'alias'].map((prefix) => prefix + '-' + query),
    )
  }
  assert.equal(search('cooldown_seconds').groups[0][0].row.id, 'title-cooldown-seconds')
  assert.equal(search('open project').groups[0][0].row.title, 'openProject')
  assert.equal(search('opneProject').suggestion, 'openProject')
  assert.equal(search('opneProject').groups.length, 0)
})

test('choices constrain search, suggestions and copy context until a reader explicitly changes scope', () => {
  const player = page('play', 'Home', { section: 'move', code: '/home\n', kind: 'command' })
  const admin = page('admin', 'Controls', {
    section: 'lock',
    when: { role: 'operator' },
    kind: 'setting',
    code: '/home configure',
    label: 'configure',
  })
  const search = createSearch([admin, player])
  const options = { choices: { role: 'player' } }
  const first = search('/home', options)
  assert.equal(first.other, true)
  assert.equal(first.groups.length, 1)
  assert.deepEqual(first.kinds, ['command'])
  assert.equal(first.groups[0][0].row.code, '/home\n')
  assert.equal(search('configuer', options).suggestion, '')
  const expanded = search('/home', { ...options, expand: true, kind: 'setting' })
  const hit = expanded.groups[0][0]
  assert.equal(hit.changed, true)
  assert.equal(resultURL(hit.row), '../admin/index.html?role=operator#lock')
  assert.equal(resultURL({ ...player, url: './index.html?v=1#old' }), './index.html?v=1#move')
})

test('multiple sections are grouped and a dispersed phrase ranks below a single section', () => {
  const rows = [
    page('one', 'Reference', { section: 'backup', body: 'save' }),
    page('one', 'Reference', { section: 'restore', body: 'recover' }),
    page('two', 'Manual', { section: 'control', body: 'save then recover' }),
    page('two', 'Manual', { section: 'shortcut', body: 'save as' }),
    page('two', 'Manual', { section: 'shortcut', body: 'save another' }),
  ]
  const search = createSearch(rows)
  assert.equal(search('').groups.length, 2)
  assert.equal(resultURL(search('').groups[0][0].row), '../one/index.html')
  assert.equal(search('manual').groups[0].length, 1)
  assert.equal(search('save').groups.find(([hit]) => hit.row.id === 'two').length, 2)
  assert.deepEqual(
    search('save recover').groups.map(([hit]) => hit.row.id),
    ['two', 'one'],
  )
})

test('distinct matching blocks under one heading retain their own complete source', () => {
  const commands = ['/home\n', '/home status\n  --verbose']
  const search = createSearch(commands.map((code) => page('same', 'Command list', { section: 'run', code })))
  assert.deepEqual(
    search('/home').groups[0].map((hit) => hit.row.code),
    commands,
  )
})

test('highlights correspond to source offsets and preserve Unicode, punctuation and spaces', () => {
  const text = '😀 서비스 계정 · C++ /home --home Open_Project'
  const found = (...terms) => matchRanges(text, terms).map(([a, b]) => text.slice(a, b))
  assert.deepEqual(found('C'), [])
  assert.deepEqual(found('ㅅㅂㅅㄱㅈ', '/home', 'open project'), ['서비스 계정', '/home', 'Open_Project'])
  assert.deepEqual(found('서비스계정', 'C++', '--home'), ['서비스 계정', 'C++', '--home'])
  assert.deepEqual(found('home'), ['home', 'home'])
})

test('keyboard shortcuts can be typeset with spaces without changing the keys', () => {
  const body = '설정 열기 Ctrl + , 창 닫기 Ctrl + -'
  const search = createSearch([page('keys', 'Shortcuts', { body })])
  assert.equal(search('Ctrl+,').groups.length, 1)
  assert.equal(search('Ctrl+,').groups[0][0].row.id, 'keys')
  assert.deepEqual(
    matchRanges(body, ['Ctrl+,']).map(([a, b]) => body.slice(a, b)),
    ['Ctrl + ,'],
  )
  assert.deepEqual(
    matchRanges(body, ['Ctrl+-']).map(([a, b]) => body.slice(a, b)),
    ['Ctrl + -'],
  )
})
