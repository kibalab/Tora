import { localize } from './i18n.js'

// This pure formatter is shared with the static renderer. It only returns text.
const quote = (value) => "'" + value.replaceAll("'", "'\\''") + "'"
const js = JSON.stringify
const encode = (value) =>
  encodeURIComponent(value).replace(/[!'()*]/g, (c) => '%' + c.charCodeAt(0).toString(16).toUpperCase())

export function requestExamples(method, path, params, payload) {
  const query = new URLSearchParams()
  for (const { name, where, value } of params) {
    if (where === 'path') path = path.replaceAll('{' + name + '}', encode(value))
    if (where === 'query' && value !== '') query.set(name, value)
  }
  const target = 'https://example.invalid' + path + (query.size ? '?' + query : '')
  const body = js(payload)
  const headers = { 'Content-Type': 'application/json' }
  const init = { method }
  let curl = 'curl --globoff ' + (method === 'HEAD' ? '--head' : '-X ' + method) + ' ' + quote(target)
  let python =
    'from urllib.request import Request, urlopen\nfrom urllib.error import HTTPError\n\nrequest = Request(\n    ' +
    js(target) +
    ',\n    method=' +
    js(method) +
    ',\n'
  if (body !== undefined) {
    init.headers = headers
    init.body = body
    curl += " \\\n  -H 'Content-Type: application/json' \\\n  --data-raw " + quote(body)
    python += '    headers=' + js(headers) + ',\n    data=' + js(body) + '.encode("utf-8"),\n'
  }
  python +=
    ')\ntry:\n    result = urlopen(request)\nexcept HTTPError as error:\n    result = error\n' +
    'with result:\n    print(result.status, result.read().decode("utf-8"))'
  const javascript =
    'const url = ' +
    js(target) +
    '\nconst response = await fetch(url, ' +
    js(init, null, 2) +
    ')\nconsole.log(response.status, await response.text())'
  return { curl, javascript, python }
}

export function initApiDemo(data) {
  const t = localize(data.site.lang)
  for (const root of document.querySelectorAll('[data-api-demo]')) {
    const get = (selector) => root.querySelector(selector)
    const all = (selector) => [...root.querySelectorAll(selector)]
    const fields = all('[data-api-param]')
    const body = get('textarea')
    const warning = get('[role=alert]')
    const copy = get('[data-api-copy]')
    const lang = all('[data-api-lang]')
    const status = get('[data-api-status]')
    const samples = all('[data-api-sample]')
    const reset = get('[data-api-reset]')
    const inputs = body ? [...fields, body] : fields
    let current = 'curl'
    function responses() {
      if (!status) return
      for (const example of all('[data-api-response]'))
        example.hidden = example.dataset.apiResponse !== status.value
    }
    function refresh() {
      warning.textContent = ''
      const params = []
      let invalid, payload
      for (const field of inputs) {
        field.removeAttribute('aria-invalid')
        const value = field.value.trim()
        if (field.required && !value) invalid ??= field
        if (field === body) {
          if (value) {
            try {
              payload = JSON.parse(value)
            } catch {
              invalid ??= field
            }
          }
        } else {
          if (value && field.dataset.apiType === 'integer' && !/^-?\d+$/.test(value)) invalid ??= field
          if (value && field.dataset.apiType === 'number' && !Number.isFinite(Number(value)))
            invalid ??= field
          params.push({ name: field.dataset.apiParam, where: field.dataset.apiIn, value })
        }
      }
      if (invalid) {
        invalid.setAttribute('aria-invalid', 'true')
        warning.textContent =
          invalid === body
            ? t(
                'JSON 본문을 확인하세요.',
                'Check the JSON request body.',
                'リクエスト本文の JSON を確認してください。',
              )
            : invalid.dataset.apiParam +
              ' · ' +
              t('필수 값과 형식을 확인하세요.', 'Check the value and its type.', '値と型を確認してください。')
      }
      const examples = invalid
        ? {}
        : requestExamples(root.dataset.apiMethod, root.dataset.apiPath, params, payload)
      for (const tab of lang) tab.setAttribute('aria-pressed', String(tab.dataset.apiLang === current))
      for (const sample of samples) {
        const language = sample.dataset.apiSample
        sample.hidden = !!invalid || current !== language
        sample.querySelector('pre').textContent = examples[language] ?? ''
      }
      copy.disabled = !!invalid
      copy.textContent = t('코드 복사', 'Copy code', 'コードをコピー')
    }
    for (const field of inputs) {
      field.disabled = false
      field.addEventListener('input', refresh)
    }
    for (const tab of lang)
      tab.addEventListener('click', () => {
        current = tab.dataset.apiLang
        refresh()
      })
    status?.addEventListener('change', responses)
    reset?.addEventListener('click', () => {
      for (const field of inputs) field.value = field.dataset.apiDefault
      if (status) status.selectedIndex = 0
      responses()
      refresh()
    })
    copy.addEventListener('click', async () => {
      const pre = get('[data-api-sample]:not([hidden]) pre')
      if (!pre) return
      try {
        await navigator.clipboard.writeText(pre.textContent)
        copy.textContent = t('복사됨', 'Copied', 'コピーしました')
      } catch {
        const range = document.createRange()
        range.selectNodeContents(pre)
        const selection = window.getSelection()
        selection.removeAllRanges()
        selection.addRange(range)
        copy.textContent = t(
          '선택한 코드를 직접 복사하세요',
          'Copy selected text manually',
          '選択したテキストを手動でコピーしてください',
        )
      }
    })
    responses()
    refresh()
    for (const node of all('[data-api-tools]')) node.hidden = false
    root.classList.add('ka-ready')
  }
}
