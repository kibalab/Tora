import { localize } from './i18n.js'

// A saved record is exclusively a reader's explicit check and its revision.
// Host observations are transient. They are never copied to this record.
export function tutorialProgress(steps, manual = {}, checks = {}) {
  const states = new Map()
  for (const step of steps) {
    const unlocked = step.requires.every((id) => states.get(id).done)
    const saved = step.check !== 'component' && manual?.[step.id] === step.revision
    const check = checks?.[step.id]
    let status = step.check === 'host' ? 'unavailable' : 'pending'
    if (
      (step.check === 'host' || step.check === 'component') &&
      check?.revision === step.revision &&
      ['passed', 'failed', 'skipped', 'unavailable'].includes(check.status)
    ) {
      status = check.status
    }
    if (!unlocked) status = 'waiting'
    const done = unlocked && (saved || status === 'passed')
    states.set(step.id, { unlocked, done, status, saved })
  }
  return states
}

export function publicContext(steps, snapshot) {
  const checks = Object.create(null)
  const fields = Object.create(null)
  for (const { id, check, revision, field } of steps) {
    if (check === 'host') {
      const item = snapshot?.checks?.[id]
      if (
        item?.revision === revision &&
        ['passed', 'failed', 'skipped', 'unavailable'].includes(item.status)
      ) {
        checks[id] = { revision, status: item.status }
      }
    }
    if (['projectName', 'appVersion', 'platform'].includes(field)) {
      const value = snapshot?.fields?.[field]
      if (
        typeof value === 'string' &&
        value.trim() &&
        value.length <= 120 &&
        !/[\u0000-\u001f\u007f\u202a-\u202e\u2066-\u2069]/.test(value)
      )
        fields[field] = value
    }
  }
  return { checks, fields }
}

export function initTutorial({ site, page }) {
  const panel = document.getElementById('kd-tutorial')
  if (!panel) return
  const t = localize(site.lang)
  const statusText = {
    pending: t('진행 전', 'Pending', '未着手'),
    waiting: t('선행 단계가 남았습니다', 'Complete earlier steps', '先に前の手順を完了してください'),
    passed: t('앱에서 확인됨', 'Verified by app', 'アプリで確認済み'),
    failed: t('앱 확인 실패', 'App check failed', 'アプリでの確認に失敗しました'),
    skipped: t('앱 확인 건너뜀', 'App check skipped', 'アプリでの確認をスキップしました'),
    unavailable: t('앱 확인 불가', 'App check unavailable', 'アプリで確認できません'),
  }
  const steps = [...panel.querySelectorAll('[data-step]')].map((row) => {
    const example = row.querySelector('[data-field]')
    return {
      row,
      input: row.querySelector('input'),
      label: row.querySelector('[data-status]'),
      example,
      field: example?.dataset.field,
      fallback: example?.textContent,
      id: row.dataset.step,
      check: row.dataset.check,
      revision: Number(row.dataset.revision),
      requires: row.dataset.requires.split(' ').filter(Boolean),
    }
  })
  const bar = panel.querySelector('.kt-progress')
  const reset = bar.querySelector('button')
  const host = panel.querySelector('.kt-host')
  const key = JSON.stringify(['tora.tutorial', site.id, page.id, page.locale, site.storageEdition])
  const manual = Object.create(null)
  let ephemeral = false
  let detached = false
  let context = publicContext(steps)
  const components = Object.create(null)
  try {
    const saved = JSON.parse(localStorage.getItem(key) || '{}')
    for (const { id, revision } of steps) {
      if (saved?.[id] === revision) manual[id] = revision
    }
  } catch {
    ephemeral = true
  }

  function persist() {
    try {
      if (Object.keys(manual).length) localStorage.setItem(key, JSON.stringify(manual))
      else localStorage.removeItem(key)
      ephemeral = false
    } catch {
      ephemeral = true
    }
  }
  function paint() {
    const states = tutorialProgress(steps, manual, { ...context.checks, ...components })
    let count = 0
    for (const step of steps) {
      const { done, saved, status, unlocked } = states.get(step.id)
      if (done) count++
      step.row.dataset.done = String(done)
      step.input.checked = saved
      step.input.disabled = !unlocked
      step.input.parentElement.hidden = step.check === 'component' || status === 'passed' && !saved
      const marked = saved && unlocked ? t('완료', 'Done', '完了') : ''
      const detail = step.check === 'component' && status !== 'waiting'
        ? done ? t('실습 완료', 'Verified', '実習完了') : t('실습 중', 'In progress', '実習中')
        : marked && status === 'pending' ? '' : statusText[status]
      step.label.textContent = [marked, detail].filter(Boolean).join(' · ')
      if (step.example) step.example.textContent = context.fields[step.field] ?? step.fallback
    }
    if (host) {
      const active = Object.keys(context.checks).length + Object.keys(context.fields).length > 0
      host.querySelector('button').hidden = !active
      host.querySelector('span').textContent = active
        ? t(
            '앱에서 받은 정보만 반영했습니다. 나머지는 공개 예시입니다.',
            'App data shown where available. Other values are public examples.',
            'アプリから取得できた情報を反映しました。ほかの値は公開サンプルです。',
          )
        : t(
            '앱 정보 없이 공개 예시를 표시합니다.',
            'No app data. Showing public examples.',
            'アプリの情報がないため、公開サンプルを表示します。',
          )
    }
    bar.querySelector('progress').value = count
    const memory = ephemeral ? t(' · 현재 화면에서만 유지', ' · Unsaved', ' · この画面でのみ有効') : ''
    bar.querySelector('output').textContent =
      count + ' / ' + steps.length + t(' 완료', ' complete', ' 完了') + memory
    if (reset) reset.disabled = !Object.keys(components).length && !Object.keys(manual).length && !Object.keys(context.checks).length
  }
  function clear() {
    context = publicContext(steps)
    paint()
  }
  for (const { id, revision, input, row } of steps) {
    row.querySelector('.kt-step').hidden = false
    input.addEventListener('change', () => {
      if (input.checked) manual[id] = revision
      else delete manual[id]
      persist()
      paint()
    })
  }
  const automatic = new Map(steps.filter(x=>x.check==='component').map(x=>[x.id,x]))
  panel.addEventListener('tora:component-result', ({detail}) => {
    if (!Array.isArray(detail)) return
    for (const {id,passed} of detail) {
      const step = automatic.get(id)
      if (step) components[id] = { revision: step.revision, status: passed ? 'passed' : 'pending' }
    }
    paint()
  })
  reset?.addEventListener('click', () => {
    document.dispatchEvent(new CustomEvent('tora:practice-reset'))
    for (const id of Object.keys(manual)) delete manual[id]
    persist()
    clear()
    steps.find(x => x.check !== 'component')?.input.focus({ preventScroll: true })
  })
  if (host) {
    // The embedding app sends a complete, synchronous snapshot on the same
    // document. No request, callback, message bridge, or executable fields.
    document.addEventListener('tora:tutorial', (event) => {
      const data = event.detail
      if (
        detached ||
        !data ||
        data.site !== site.id ||
        data.page !== page.id ||
        data.locale !== page.locale ||
        data.edition !== page.edition
      )
        return
      context = publicContext(steps, data)
      paint()
    })
    document.addEventListener('tora:logout', clear)
    window.addEventListener('pagehide', clear)
    window.addEventListener('popstate', clear)
    host.querySelector('button').addEventListener('click', () => {
      detached = true
      clear()
      steps.find(x => x.check !== 'component')?.input.focus({ preventScroll: true })
    })
  }
  bar.hidden = false
  paint()
}
