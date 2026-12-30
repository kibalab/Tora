(async () => {
  const $ = selector => document.querySelector(selector)
  const text = label => [...document.querySelectorAll('#translation-view button')].find(b => b.textContent === label)
  const ready = () => !$('#translation-view').inert && !$('#manage-translations').disabled
  const wait = async (description, test) => {
    for (let i = 0; i < 280; i++) {
      if (ready() && test()) return
      if ($('#translations[open]') && !$('#translation-alert').hidden) break
      await new Promise(resolve => setTimeout(resolve, 50))
    }
    throw Error(description + ' · ' + document.body.innerText.slice(0, 1700))
  }
  const edit = value => {
    const source = $('#source')
    source.value = value
    source.dispatchEvent(new Event('input', { bubbles: true }))
    $('#manage-translations').click()
  }
  const cell = state => [...document.querySelectorAll('#translation-view tbody tr')].find(row =>
    row.querySelector('code')?.textContent === 'roles')?.querySelector('[data-state="' + state + '"]')
  await wait('initial page', () => $('#source').value.includes('Maximum 8.'))
  $('#manage-translations').click()
  await wait('translation manager', () => text('언어 추가'))
  if ($('#translations select[aria-label="비교 언어"]')) throw Error('unexpected language picker')
  text('언어 추가').click()
  await wait('language form', () => $('.compare-new'))
  const form = $('.compare-new')
  const [code, label] = form.querySelectorAll('input')
  code.value = 'ko'
  label.value = '한국어'
  form.requestSubmit()
  await wait('missing', () => cell('missing'))
  cell('missing').click()
  await wait('copy', () => text('원문 복사해 시작'))
  text('원문 복사해 시작').click()
  await wait('open copy', () => !$('#translations').open && $('#path').textContent === 'translations/ko/roles.md')
  edit('# 역할\n\n최대 8.')
  await wait('unreviewed', () => cell('unreviewed'))
  cell('unreviewed').click()
  await wait('review', () => text('검토 완료'))
  text('검토 완료').click()
  await wait('current', () => cell('current'))
  cell('source').click()
  await wait('source', () => !$('#translations').open && $('#path').textContent === 'docs/roles.md')
  edit($('#source').value.replace('Maximum 8.', 'Maximum 4.'))
  await wait('stale', () => cell('stale'))
  cell('stale').click()
  await wait('previous/current', () => $('.compare-pair')?.textContent.includes('Maximum 4.'))
  const pair = $('.compare-pair').textContent
  if (!pair.includes('Maximum 8.') || pair.includes('More.')) throw Error('unexpected paragraph range')
  text('목록으로').click()
  await wait('back to table', () => text('버전 비교'))
  text('버전 비교').click()
  await wait('edition changes', () => cell('changed'))
  cell('changed').click()
  await wait('show changes', () => $('.compare-pair')?.textContent.includes('Maximum 16.'))
  return $('.compare-pair').textContent.includes('Maximum 4.')
})()
