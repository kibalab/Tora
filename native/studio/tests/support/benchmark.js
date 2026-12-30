// Preserve the 0.10.1 mixed-language benchmark and its first-run samples.
const words = [
  'C',
  'C#',
  'C++',
  '/home',
  '--home',
  'stargate.home',
  'cooldown-seconds',
  'Ctrl+,',
  'openProject',
  '서비스 계정',
]
const queries = words.concat([
  'ㅅㅂㅅㄱㅈ',
  '서비스계정',
  'service account',
  'opneProject',
  '권한',
  'action',
  '열리지 않아요',
])
const index = Array.from({ length: 5000 }, (_, i) => {
  const p = Math.floor(i / 5)
  const word = words[p % words.length]
  const ko = p % 3 !== 2
  return {
    id: 'p' + p,
    title: (ko ? '설정' : 'Settings') + ' ' + p,
    group: 'Reference',
    description: ko ? '명령어와 설정 항목 안내' : 'Commands and options for this page',
    url: '../' + p + '/index.html',
    section: 's' + (i % 5),
    label: i % 5 === 0 ? word : 'Part ' + (i % 5),
    kind: 'guide',
    body: (ko
      ? '이 항목은 로컬 도움말에 포함되어 있습니다. 읽기 권한이 있는 폴더를 선택하세요. '
      : 'Select a readable folder in the documentation window. You can search for a different action on this page. '
    ).repeat(4),
    code: i % 5 ? 'example' + i + '()' : word,
    symbols: i % 5 ? [] : [{ name: word, kind: 'command' }],
    when: i % 5 === 4 ? { role: 'operator' } : {},
  }
})
window.__KD_INDEX = index
window.measureSearch = () => {
  const input = document.querySelector('.ks-dialog input[type=search]')
  const grid = document.querySelector('.ks-grid')
  const start = performance.now()
  document.querySelector('[data-search]').click()
  grid.getBoundingClientRect()
  const firstOpen = performance.now() - start
  const elapsed = []
  const top = []
  for (let round = 0; round < 10; round++) {
    for (const q of queries) {
      const now = performance.now()
      input.value = q
      input.dispatchEvent(new Event('input'))
      grid.getBoundingClientRect()
      elapsed.push(performance.now() - now)
      if (!round) {
        const paths = [...grid.querySelectorAll('a')].slice(0, 3).map((a) => a.getAttribute('href'))
        top.push({ q, paths, proposal: document.querySelector('.ks-empty button')?.textContent })
      }
    }
  }
  const firstQuery = elapsed[0]
  elapsed.splice(0, queries.length)
  elapsed.sort((a, b) => a - b)
  return {
    firstOpen,
    firstQuery,
    top,
    p50: elapsed[Math.floor(elapsed.length * 0.5)],
    p95: elapsed[Math.floor(elapsed.length * 0.95)],
  }
}
