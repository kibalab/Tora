// Preserve nested syntax spans across a newline. Numeric decoration comes
// from CSS. Retain actual newline text for selection and in-page search.
function decorateSource(code, ranges, element) {
  const lines = [element('span', 'kd-source')]
  const stack = []
  function visit(node) {
    if (node.nodeType === Node.TEXT_NODE) {
      let first = true
      for (const text of node.data.split('\n')) {
        if (!first) {
          lines.push(element('span', 'kd-source'))
          for (let i = 0; i < stack.length; i++) {
            stack[i] = stack[i].cloneNode(false)
            const parent = stack[i - 1] || lines.at(-1)
            parent.append(stack[i])
          }
        }
        first = false
        if (text) (stack.at(-1) || lines.at(-1)).append(text)
      }
    } else if (node.nodeType === Node.ELEMENT_NODE) {
      const copy = node.cloneNode(false)
      const parent = stack.at(-1) || lines.at(-1)
      parent.append(copy)
      stack.push(copy)
      node.childNodes.forEach(visit)
      stack.pop()
    }
  }
  code.childNodes.forEach(visit)
  const trailing = lines.length > 1 && !lines.at(-1).textContent
  if (trailing) lines.pop()
  const highlights = (ranges || '').split(',').map((s) => s.trim().split('-').map(Number))
  const fragment = document.createDocumentFragment()
  lines.forEach((line, index) => {
    const n = index + 1
    line.dataset.line = String(n)
    if (highlights.some(([start, end = start]) => n >= start && n <= end)) line.classList.add('highlight')
    if (index) fragment.append('\n')
    fragment.append(line)
  })
  if (trailing) fragment.append('\n')
  code.replaceChildren(fragment)
  return lines.length
}

// Keep choices.js as the sole owner of the options, event handlers and
// selection. Only blocks whose *every* case contains exactly one code block
// can replace a code title. Mixed content and warning messages stay in flow.
const pickers = new WeakMap()

function pickerFor(pre) {
  const branch = pre.parentElement
  const group = branch.parentElement
  if (!branch.hasAttribute('data-case') || !group?.hasAttribute('data-group')) return
  if (pickers.has(group)) return pickers.get(group)
  const control = group.querySelector(':scope > [data-control]')
  if (!control) return
  const branches = [...group.querySelectorAll(':scope > [data-case]')]
  if (
    !branches.every((item) => {
      const content = [...item.childNodes].filter((node) =>
        node.nodeType === Node.ELEMENT_NODE ? !node.matches('.kd-fallback') : node.textContent.trim(),
      )
      return content.length === 1 && content[0].matches?.('pre') && content[0].querySelector('code')
    })
  )
    return

  const picker = {
    update() {
      const selected = branches.find((item) => !item.hidden)
      const bar = selected?.querySelector('.kd-code-bar')
      if (bar && !control.hidden && !control.querySelector('[role=alert]')) {
        if (control.parentNode !== bar) bar.prepend(control)
      } else picker.restore()
    },
    restore() {
      if (control.parentNode !== group) group.prepend(control)
    },
  }
  pickers.set(group, picker)
  document.addEventListener('kd:change', picker.update)
  return picker
}

// The folded class always reflects the requested state. A temporary animation
// covers the change in height, so cancelling it reveals the natural layout.
function animateHeight(pre, from, to) {
  if (Math.abs(from - to) < 1) return
  pre.style.setProperty('--kd-code-from', from + 'px')
  pre.style.setProperty('--kd-code-to', to + 'px')
  pre.classList.add('kd-resizing')
  let motion = pre.getAnimations().find((effect) => effect.animationName === 'kd-resize-code')
  function finish() {
    pre.classList.remove('kd-resizing')
    pre.style.removeProperty('--kd-code-from')
    pre.style.removeProperty('--kd-code-to')
    if (motion) {
      motion.onfinish = motion.oncancel = null
      motion.cancel()
      motion = null
      window.removeEventListener('resize', finish)
      document.removeEventListener('kd:change', finish)
    }
  }
  if (!motion) return finish()
  motion.onfinish = motion.oncancel = finish
  window.addEventListener('resize', finish)
  document.addEventListener('kd:change', finish)
  return finish
}

export function enhanceCode(pre, t, modal, copy, { element, icon, button }) {
  const code = pre.querySelector('code')
  if (!code) return
  const picker = pickerFor(pre)
  const raw = pre.dataset.raw ?? code.textContent
  const count = decorateSource(code, pre.dataset.lines, element)
  const frame = element('div', 'kd-code wrap')
  frame.style.setProperty('--kd-digits', String(count).length + 'ch')
  pre.replaceWith(frame)
  pre.tabIndex = 0

  const label = pre.dataset.title || pre.dataset.lang || ''
  const bar = element('div', 'kd-code-bar')
  const title = element('span', 'kd-code-title', label)
  title.title = label
  bar.append(title)
  frame.append(bar, pre)
  if (count === 1 && !pre.dataset.title) frame.classList.add('single')
  picker?.update()

  if (count > 1) {
    const menu = element('details', 'kd-pop kd-code-menu')
    const trigger = element('summary')
    trigger.title = t('코드 더보기', 'More code options', 'コードのその他の操作')
    trigger.setAttribute('aria-label', trigger.title)
    trigger.append(icon('more'))
    const options = element('div', 'kd-menu')
    menu.append(trigger, options)
    menu.addEventListener('toggle', () => {
      if (!menu.open) return
      const { top, bottom } = trigger.getBoundingClientRect()
      const height = options.offsetHeight + 10
      const head = document.querySelector('.kd-mast')?.offsetHeight || 0
      menu.classList.toggle('above', bottom + height > innerHeight && top - head > height)
    })
    // WebKit can focus the tabindex=-1 <main> on a button press, dismissing
    // the menu before the pointer is released. Focus the actual action.
    options.addEventListener('mousedown', (event) => {
      const action = event.target.closest('button')
      if (action && event.button === 0) {
        event.preventDefault()
        action.focus({ preventScroll: true })
      }
    })
    menu.addEventListener('keydown', (event) => {
      if (menu.open && event.key === 'Escape' && !event.isComposing) event.preventDefault()
    })
    function close() {
      menu.open = false
      trigger.focus({ preventScroll: true })
    }
    const wrap = element('button', 'kd-wrap', t('줄 바꿈', 'Wrap', '折り返し'))
    wrap.type = 'button'
    wrap.title = t('자동 줄 바꿈', 'Wrap lines', '行を折り返す')
    wrap.setAttribute('aria-label', wrap.title)
    wrap.setAttribute('aria-pressed', 'true')
    wrap.addEventListener('click', () => {
      stopMotion?.()
      wrap.setAttribute('aria-pressed', String(frame.classList.toggle('wrap')))
    })
    bar.append(wrap, menu)

    const numbers = button('numbers', t('줄 번호', 'Line numbers', '行番号'), () => {
      stopMotion?.()
      numbers.setAttribute('aria-pressed', String(frame.classList.toggle('numbers')))
      close()
    })
    numbers.setAttribute('aria-pressed', 'false')
    numbers.append(numbers.title)
    options.append(numbers)

    let fold
    let more
    let stopMotion
    function setFolded(value, userAction = false) {
      if (!more) return
      const animate =
        userAction &&
        pre.getAnimations &&
        window.matchMedia?.('screen and (prefers-reduced-motion: no-preference)').matches
      // Read the current interpolated height before cancelling a rapid reversal.
      const from = animate ? pre.getBoundingClientRect().height : 0
      stopMotion?.()
      stopMotion = undefined
      more.classList.toggle('kd-turn', !!animate)
      frame.classList.toggle('folded', value)
      fold.setAttribute('aria-pressed', String(value))
      more.firstChild.data = value
        ? t('코드 전체 보기', 'Show all lines', 'すべての行を表示')
        : t('코드 접기', 'Collapse code', 'コードを折りたたむ')
      more.setAttribute('aria-expanded', String(!value))
      if (userAction && value) frame.scrollIntoView({ block: 'nearest', behavior: 'instant' })
      if (from) stopMotion = animateHeight(pre, from, pre.getBoundingClientRect().height)
      if (userAction && !value && document.activeElement === more && more.matches(':focus-visible')) {
        pre.focus({ preventScroll: true })
      }
    }
    if (count > 12) {
      fold = button('fold', t('코드 접기', 'Collapse code', 'コードを折りたたむ'), () => {
        close()
        setFolded(!frame.classList.contains('folded'), true)
      })
      fold.dataset.fold = ''
      fold.append(fold.title)
      options.append(fold)
      more = element('button', 'kd-more')
      more.type = 'button'
      more.append(document.createTextNode(''), icon('down'))
      more.addEventListener('click', () => {
        setFolded(!frame.classList.contains('folded'), true)
      })
      frame.append(more)
      setFolded(count > 22)
      pre.addEventListener('kd:reveal', () => setFolded(false))
    }
    const expand = button('expand', t('코드 크게 보기', 'Expand code', 'コードを拡大'), () => {
      close()
      stopMotion?.()
      const folded = frame.classList.contains('folded')
      // The selector must stay with its group while the code is in a dialog.
      picker?.restore()
      modal.show('code', label || t('코드', 'Code', 'コード'), frame, () => {
        menu.open = false
        setFolded(folded)
        picker?.update()
        trigger.focus({ preventScroll: true })
      })
      setFolded(false)
    })
    expand.dataset.expand = ''
    expand.append(expand.title)
    options.append(expand)
  }
  const copyButton = button('copy', t('코드 복사', 'Copy code', 'コードをコピー'), () =>
    copy(copyButton, raw),
  )
  copyButton.classList.add('kd-copy')
  copyButton.append(t('복사', 'Copy', 'コピー'))
  bar.append(copyButton)
}
