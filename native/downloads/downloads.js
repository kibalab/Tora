// The archive builder prepends the translated labels to this file.
const preferred = new URLSearchParams(location.search).get('lang')
const lang = Object.hasOwn(labels, preferred) ? preferred : 'ko'
const copy = labels[lang]
document.documentElement.lang = lang
document.title = copy.title + ' · Tora ' + document.querySelector('.heading > span').textContent
for (const item of document.querySelectorAll('[data-text]')) item.textContent = copy[item.dataset.text]
const suffix = lang === 'ko' ? '/' : '/' + lang + '/'
document.querySelector('[data-home]').href = suffix
document.querySelector('[data-guide]').href = '/docs' + suffix
const menu = document.querySelector('.languages')
menu.querySelector('[lang="' + lang + '"]').setAttribute('aria-current', 'page')
menu.hidden = false

for (const button of document.querySelectorAll('.hash button')) {
  button.hidden = false
  let timer
  button.addEventListener('click', async () => {
    const code = button.previousElementSibling
    try {
      await navigator.clipboard.writeText(code.textContent)
      button.textContent = copy.copied
    } catch {
      const range = document.createRange()
      range.selectNodeContents(code)
      const selection = window.getSelection()
      selection.removeAllRanges()
      selection.addRange(range)
      button.textContent = copy.manual
    }
    clearTimeout(timer)
    timer = setTimeout(() => { button.textContent = copy.copy }, 2400)
  })
}
