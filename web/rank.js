// Local search. Only the supplied page index and this site's vocabulary participate.
const fold = (text) => text.normalize('NFKC').toLowerCase()
const compact = (text) => text.replace(/[\s_-]+/gu, '')
const shortcut = (text) => text.replace(/\s+/gu, '')
const initials = (text) =>
  text.replace(/[가-힣]/gu, (ch) =>
    String.fromCharCode(0x1100 + Math.floor((ch.charCodeAt(0) - 0xac00) / 588)),
  )

function needle(text) {
  const literal = fold(text)
  const korean = /^[\u1100-\u1112\s]+$/u.test(literal)
  if (literal.includes('+') && !literal.includes('++')) {
    return { literal, small: shortcut(literal), key: 'shortcut' }
  }
  // Keep punctuated symbols literal. Joining words should never turn --home into /home.
  const join = /^[\p{L}\p{N}][\p{L}\p{N}\s_-]+$/u.test(literal)
  return { literal, small: join || korean ? compact(literal) : '', korean, key: korean ? 'korean' : 'small' }
}

function field(text) {
  const literal = fold(text || '')
  const small = compact(literal)
  return {
    literal,
    small,
    korean: /[가-힣]/u.test(small) ? initials(small) : '',
    shortcut: literal.includes('+') ? shortcut(literal) : '',
  }
}

function offset(haystack, term, from = 0) {
  let i = haystack.indexOf(term, from)
  // Single letter language names must also work in prose and snippets.
  if (term === 'c') {
    while (i !== -1 && (/[a-z0-9_]/.test(haystack[i - 1] || '') || /[a-z0-9_+#]/.test(haystack[i + 1] || '')))
      i = haystack.indexOf(term, i + 1)
  }
  return i
}

function quality(f, q) {
  const at = offset(f.literal, q.literal)
  if (at >= 0) return f.literal === q.literal ? 5 : at === 0 ? 3 : 2
  if (!q.small) return 0
  const joined = f[q.key]
  if (joined === q.small) return 4
  return joined.includes(q.small) ? 1 : 0
}

// Highlight original UTF-16 offsets even when display text has spaces, full-width
// characters or mixed-case identifiers. Only materialize maps for visible previews.
export function matchRanges(source, terms) {
  const ranges = []
  const indexed = field(source)
  const maps = {}
  for (const term of terms) {
    if (!term) continue
    const q = needle(term)
    const key = offset(indexed.literal, q.literal) >= 0 ? 'literal' : q.key
    const text = indexed[key]
    const target = key === 'literal' ? q.literal : q.small
    if (!target || !text.includes(target)) continue
    const remap = key !== 'literal' || indexed.literal.length !== source.length
    if (remap && !maps[key]) {
      const spans = []
      let pos = 0
      for (const cp of source) {
        const len = (
          key === 'literal' ? fold(cp) : key === 'shortcut' ? shortcut(fold(cp)) : compact(fold(cp))
        ).length
        for (let n = 0; n < len; n++) spans.push([pos, pos + cp.length])
        pos += cp.length
      }
      maps[key] = spans
    }
    for (let i = offset(text, target); i >= 0; i = offset(text, target, i + target.length)) {
      const end = i + target.length
      const startPos = maps[key]?.[i]?.[0] ?? i
      const endPos = maps[key]?.[end - 1]?.[1] ?? end
      ranges.push([startPos, endPos])
    }
  }
  const merged = []
  for (const span of ranges.sort((a, b) => a[0] - b[0])) {
    const last = merged.at(-1)
    if (last && last[1] > span[0]) last[1] = Math.max(last[1], span[1])
    else merged.push(span)
  }
  return merged
}

// A single change (including an adjacent transposition) or two for longer terms.
// Bounded on both dimensions and only run for explicit no-result queries.
function distance(a, b, limit) {
  if (Math.abs(a.length - b.length) > limit) return Infinity
  let prior
  let row = Array.from({ length: b.length + 1 }, (_, i) => i)
  for (let i = 1; i <= a.length; i++) {
    const next = [i]
    let min = Infinity
    for (let j = 1; j <= b.length; j++) {
      let cost = Math.min(row[j] + 1, next[j - 1] + 1, row[j - 1] + (a[i - 1] === b[j - 1] ? 0 : 1))
      if (i >= 2 && j >= 2 && a[i - 1] === b[j - 2] && a[i - 2] === b[j - 1]) {
        cost = Math.min(cost, prior[j - 2] + 1)
      }
      next[j] = cost
      min = Math.min(min, cost)
    }
    if (min > limit) return Infinity
    prior = row
    row = next
  }
  return row.at(-1)
}

function suggest(q, rows) {
  const text = q.literal
  if (text.length < 3 || text.length > 48 || q.korean) return ''
  let best = text.length > 7 ? 2 : 1
  let candidate = ''
  const tried = new Set()
  for (const { names } of rows) {
    for (const name of names) {
      if (!name || tried.has(name)) continue
      tried.add(name)
      const d = distance(text, fold(name), best)
      if (d <= best && d) {
        best = d - 1
        candidate = name
        if (!best) return candidate
      }
    }
  }
  return candidate
}

function prepare(row) {
  const names = [
    ...(row.symbols || []).map((symbol) => symbol.name),
    row.label,
    row.title,
    ...(row.aliases || []),
  ]
  return {
    row,
    names,
    title: field(row.title),
    label: field(row.label),
    code: field(row.code),
    body: field(row.body),
    description: field(row.description),
    symbols: (row.symbols || []).map(({ name, kind }) => ({ name, kind, value: field(name) })),
    aliases: (row.aliases || []).map(field),
  }
}

function score(entry, q) {
  let rank = 0
  let local = false
  let kind = entry.row.kind || 'guide'
  let symbol = ''
  for (const item of entry.symbols) {
    const match = quality(item.value, q)
    const weight = match === 5 ? 120 : match === 4 ? 84 : match ? 55 + match : 0
    if (weight > rank) {
      rank = weight
      local = true
      symbol = item.name
      kind = item.kind || kind
    }
  }
  const head = quality(entry.label, q)
  if (head) {
    rank = Math.max(rank, head >= 4 ? 80 + head : 60 + head)
    local = true
  }
  if (quality(entry.code, q)) {
    rank = Math.max(rank, 45)
    local = true
  }
  if (quality(entry.body, q)) {
    rank = Math.max(rank, 35)
    local = true
  }
  const title = quality(entry.title, q)
  if (title) rank = Math.max(rank, title >= 4 ? 90 + title : 65 + title)
  if (!rank && quality(entry.description, q)) rank = 33
  for (const alias of entry.aliases) {
    if (quality(alias, q)) {
      rank = Math.max(rank, 25)
      break
    }
  }
  return rank ? { rank, local, kind, symbol } : null
}

function conditions(when, choices = {}) {
  return Object.entries(when || {})
    .map(([key, v]) => [key, Array.isArray(v) ? (v.includes(choices[key]) ? choices[key] : v[0]) : v])
    .sort(([a], [b]) => a.localeCompare(b))
}

export function resultURL(row) {
  const [path, query] = row.url.split('#')[0].split('?')
  const params = new URLSearchParams(query)
  for (const [key, value] of conditions(row.when)) params.set(key, value)
  return path + (params.size ? '?' + params : '') + (row.section ? '#' + encodeURIComponent(row.section) : '')
}

function queryPlan(input, dictionary) {
  const query = needle(input)
  const words = input.split(/\s+/u).filter(Boolean).slice(0, 12)
  const alternatives = []
  for (const group of dictionary) {
    if (!group.some((alias) => quality(field(alias), query) >= 4)) continue
    for (const name of group) {
      if (fold(name) !== query.literal) alternatives.push({ name, query: needle(name) })
    }
  }
  return { input, query, alternatives, words, tokens: words.length > 1 ? words.map(needle) : [] }
}

function find(entry, plan, scattered, key) {
  if (!plan.input) return { rank: 1, kind: entry.row.kind || 'guide', terms: [] }
  const exact = score(entry, plan.query)
  if (exact) return { ...exact, terms: [plan.input] }
  if (plan.tokens.length) {
    let rank = 0
    let representative
    let matches = 0
    const group = scattered.get(key) || { found: new Set(), entry }
    for (let i = 0; i < plan.tokens.length; i++) {
      const part = score(entry, plan.tokens[i])
      if (!part) continue
      group.found.add(i)
      matches++
      if (!representative || part.symbol || (!representative.local && part.local)) representative = part
      rank += part.rank
    }
    if (matches === plan.tokens.length) {
      return { ...representative, rank: Math.min(55, rank / matches - 1), terms: plan.words }
    }
    if (matches) scattered.set(key, group)
  }
  for (const alias of plan.alternatives) {
    const match = score(entry, alias.query)
    if (match) return { ...match, rank: 15 + match.rank / 20, terms: [alias.name] }
  }
  return null
}

function groupResults(hits) {
  const groups = new Map()
  for (const hit of hits.sort((a, b) => b.rank - a.rank)) {
    const { row } = hit
    const id = row.pageId || row.id
    if (!groups.has(id)) groups.set(id, new Map())
    const group = groups.get(id)
    // Repeated page titles should only generate a single destination.
    if (!hit.local && group.size) continue
    const key = JSON.stringify([resultURL(row), hit.local ? row.code || '' : ''])
    if (!group.has(key)) group.set(key, hit)
  }
  return Array.from(groups.values(), (group) => Array.from(group.values()))
}

// Browsing should cost one lightweight pass, even for books with long code blocks.
// Keep the author's navigation order, and only list pages in the current scope.
function browse(index, choices) {
  const pages = new Map()
  let other = false
  for (const entry of index) {
    if (conditions(entry.when, choices).some(([key, value]) => choices[key] !== value)) {
      other = true
      continue
    }
    const id = entry.pageId || entry.id
    if (pages.has(id)) continue
    const { title, url, group } = entry
    pages.set(id, [{ row: { id, title, url, group }, terms: [], kind: entry.kind || 'guide' }])
  }
  const groups = [...pages.values()]
  return { groups, other, kinds: [...new Set(groups.map(([hit]) => hit.kind))], filter: '', suggestion: '' }
}

export function createSearch(index, dictionary = []) {
  let rows
  return (input, { choices = {}, expand = false, kind = '' } = {}) => {
    if (!input.trim() && !expand && !kind) return browse(index, choices)
    rows ??= index.map(prepare)
    const hits = []
    const scattered = new Map()
    const visible = []
    const plan = queryPlan(input.trim().slice(0, 200), dictionary)
    let other = false
    for (const entry of rows) {
      const values = conditions(entry.row.when, choices)
      const row = Object.values(entry.row.when || {}).some(Array.isArray)
        ? { ...entry.row, when: Object.fromEntries(values) }
        : entry.row
      const changed = values.some(([key, value]) => choices[key] !== value)
      if (changed) other = true
      if (changed && !expand) continue
      visible.push(entry)
      // Never combine sections requiring conflicting choices.
      const key = plan.tokens.length && JSON.stringify([row.pageId || row.id, changed ? values : []])
      const match = find(row === entry.row ? entry : { ...entry, row }, plan, scattered, key)
      if (match) {
        // A page title or page alias should open the introduction. A section hit
        // must retain its exact target, choice and complete source block.
        const target = match.local
          ? row
          : {
              ...row,
              section: '',
              label: '',
              body: '',
              code: '',
              when: changed ? row.when : {},
            }
        hits.push({ ...match, row: target, changed, rank: match.rank - (changed ? 0.5 : 0) })
      }
    }
    for (const { found, entry } of scattered.values()) {
      if (found.size !== plan.tokens.length) continue
      const row = entry.row
      hits.push({
        row,
        terms: plan.words,
        rank: 5,
        kind: row.kind || 'guide',
        changed: conditions(row.when).some(([name, value]) => choices[name] !== value),
      })
    }
    const kinds = [...new Set(hits.map((hit) => hit.kind))]
    const filter = kinds.includes(kind) ? kind : ''
    return {
      groups: groupResults(filter ? hits.filter((hit) => hit.kind === filter) : hits),
      other,
      kinds,
      filter,
      suggestion: hits.length ? '' : suggest(plan.query, visible),
    }
  }
}
