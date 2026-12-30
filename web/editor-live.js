// The iframe contains the actual compiled page. Edit only the source range
// that produced a block, never the HTML or the reader's enhanced controls.
function liveEditor({ source, changed, invalidate, render, composition, position, save, link }) {
  let page, edit, enabled = false
  const undo = [], redo = []
  const hint = document.getElementById('live-hint')
  const visible = () => enabled && page && !source.disabled && !source.readOnly && page.value === source.value
  function label() {
    hint.textContent = !edit ? '본문을 눌러 수정' : 'Tab 이동 · Esc 완료'
  }
  function mark() {
    if (!page) return
    const editing = visible()
    page.document.documentElement.toggleAttribute('data-tora-live', Boolean(editing))
    for (const { node, tab } of page.items) {
      if (editing) node.tabIndex = 0
      else if (tab === null) node.removeAttribute('tabindex')
      else node.setAttribute('tabindex', tab)
    }
  }
  function setMode(active) {
    if (!active) finish()
    enabled = active
    mark()
  }
  function clear() {
    edit = page = undefined
    undo.length = redo.length = 0
    label()
  }
  function remember(change) {
    redo.length = 0
    undo.push(change)
    if (undo.length > 40) undo.shift()
  }
  function history(back) {
    const from = back ? undo : redo
    if (!enabled || edit || !from.length || source.disabled || source.readOnly) return false
    const change = from.at(-1)
    const { start, before, after } = change
    const removed = back ? after : before
    if (source.value.slice(start, start + removed.length) !== removed) return false
    source.setRangeText(back ? before : after, start, start + removed.length, 'end')
    ;(back ? redo : undo).push(from.pop())
    mark()
    changed()
    render()
    return true
  }
  function finish() {
    if (!edit) return
    const { input, block, before, start, after, prefix, suffix } = edit
    const edited = before !== after
    if (edited) {
      remember({ start, before, after })
      const delta = after.length - before.length
      for (const item of page.items) {
        if (item !== block && item.start >= block.end) {
          item.start += delta
          item.end += delta
        }
      }
      block.end += delta
      page.pending = true
      // Keep a corrected block clickable even if the new markup can't be
      // rendered yet. No user text is interpreted as DOM.
      if (block.append) {
        const node = page.document.createElement('p')
        node.textContent = input.value
        node.className = 'tora-pending'
        block.node.before(node)
        const added = { node, tag: 'p', start: start + prefix.length, end: block.end - suffix.length }
        page.items.splice(page.items.indexOf(block), 0, added)
        bind(added)
        mark()
        block.start = block.end = source.value.length
      } else {
        if (block.insert) {
          block.start += prefix.length
          block.end -= suffix.length
          delete block.insert
        }
        if (!block.node.matches('button')) {
          block.node.textContent = input.value || '빈 문단'
          block.node.classList.add('tora-pending')
        }
      }
    } else if (block.insert) {
      page.items.splice(page.items.indexOf(block), 1)
      block.node.remove()
    }
    edit = undefined
    composition(false)
    input.remove()
    block.node.classList.remove('tora-editing')
    label()
    if (page.pending) render()
  }
  function paragraph(block) {
    finish()
    if (block.append) return begin(block)
    const node = page.document.createElement('p')
    if (block.tag === 'h1') page.document.getElementById('kd-content').prepend(node)
    else block.node.after(node)
    const item = { node, tag: 'p', start: block.end, end: block.end, insert: true }
    page.items.splice(page.items.indexOf(block) + 1, 0, item)
    bind(item)
    mark()
    begin(item)
  }
  function focus() {
    if (!visible() || edit) return false
    begin(page.items.find(item => item.tag === 'h1') || page.items[0])
    return true
  }
  function place(event, node, value) {
    const d = node.ownerDocument
    if (!event?.detail) return value.length
    const point = d.caretPositionFromPoint?.(event.clientX, event.clientY)
    const range = !point && d.caretRangeFromPoint?.(event.clientX, event.clientY)
    const part = point?.offsetNode ?? range?.startContainer
    if (part?.nodeType !== 3 || !node.contains(part)) return value.length
    const index = value.indexOf(part.data)
    return index < 0 ? value.length : index + (point?.offset ?? range.startOffset)
  }
  function begin(block, event) {
    if (!visible() || edit?.block === block) return
    finish()
    invalidate()
    const { document: d, value: original } = page
    const { start, end, tag, node, append, insert } = block
    const before = original.slice(start, end)
    // Keep heading markers, explicit anchors and Setext underlines intact.
    const heading = /^h[1-6]$/.test(tag)
    const prefix = insert ? '\n\n' : append ? (original.endsWith('\n\n') ? '' : original.endsWith('\n') ? '\n' : '\n\n')
      : heading ? before.match(/^ {0,3}#{1,6}[ \t]+/)?.[0] || '' : ''
    const suffix = append ? '\n' : insert ? '' : heading
      ? before.match(/(?:[ \t]+\{#[^{}\s]+\})?(?:[ \t]+#+[ \t]*|\n {0,3}[=-]+[ \t]*)?$/)?.[0] || '' : ''
    const input = d.createElement('textarea')
    input.value = before.slice(prefix.length, before.length - suffix.length)
    input.className = 'tora-inline'
    input.dataset.kind = tag
    input.spellcheck = false
    input.rows = 1
    input.placeholder = 'Markdown으로 작성하세요'
    input.setAttribute('aria-label', heading ? '제목 편집' : tag === 'yaml' ? '문서 설정 편집' : '본문 편집')
    const caret = place(event, node, input.value)
    const style = d.defaultView.getComputedStyle(node)
    if (heading || tag === 'p' && !append) {
      for (const key of ['fontSize', 'lineHeight', 'fontWeight', 'letterSpacing', 'marginTop', 'marginBottom'])
        input.style[key] = style[key]
    }
    edit = { input, block, before, after: before, start, prefix, suffix }
    label()
    const resize = () => {
      input.style.height = 'auto'
      input.style.height = input.scrollHeight + 'px'
    }
    function select() {
      if (input !== edit?.input) return
      const base = start + prefix.length
      source.setSelectionRange(base + input.selectionStart, base + input.selectionEnd)
      position()
    }
    input.oninput = () => {
      if (input !== edit?.input || !visible()) return
      edit.after = (append || insert) && !input.value ? '' : prefix + input.value + suffix
      source.value = page.value = original.slice(0, start) + edit.after + original.slice(end)
      resize()
      select()
      changed()
    }
    input.onselect = input.onkeyup = input.onclick = select
    input.addEventListener('compositionstart', () => composition(true))
    input.addEventListener('compositionend', () => composition(false))
    input.onblur = () => {
      // Don't swap the frame under the pointer when the next block is clicked.
      setTimeout(() => {
        if (edit?.input === input && d.activeElement !== input && !document.querySelector('#link[open]')) finish()
      }, 0)
    }
    function replace(value) {
      if (edit?.input !== input) return
      input.focus()
      if (!d.execCommand?.('insertText', false, value)) {
        input.setRangeText(value, input.selectionStart, input.selectionEnd, 'end')
        input.oninput()
      }
    }
    input.onkeydown = e => {
      e.stopPropagation()
      if (e.isComposing || e.keyCode === 229) return
      const command = e.ctrlKey || e.metaKey
      if (command && e.key.toLowerCase() === 's') {
        e.preventDefault()
        save()
      } else if (command && e.key.toLowerCase() === 'k') {
        e.preventDefault()
        link(input.value.slice(input.selectionStart, input.selectionEnd), replace)
      } else if (command && ['b', 'i'].includes(e.key.toLowerCase())) {
        e.preventDefault()
        const marker = e.key.toLowerCase() === 'b' ? '**' : '*'
        const text = input.value.slice(input.selectionStart, input.selectionEnd) || '강조'
        const from = input.selectionStart + marker.length
        replace(marker + text + marker)
        input.setSelectionRange(from, from + text.length)
      } else if (e.key === 'Escape' || e.key === 'Enter' && command) {
        e.preventDefault()
        finish()
        node.focus({ preventScroll: true })
      } else if (e.key === 'Enter' && (heading || tag === 'p') && !e.shiftKey && input.value &&
        input.selectionStart === input.value.length) {
        e.preventDefault()
        paragraph(block)
      } else if (e.key === 'Tab') {
        const next = page.items[page.items.indexOf(block) + (e.shiftKey ? -1 : 1)]
        if (next) {
          e.preventDefault()
          begin(next)
        }
      }
    }
    node.before(input)
    node.classList.add('tora-editing')
    resize()
    input.focus({ preventScroll: true })
    input.setSelectionRange(caret, caret)
    select()
    input.scrollIntoView({ block: 'nearest' })
  }
  function bind(item) {
    const node = item.node
    item.tab = node.getAttribute('tabindex')
    node.dataset.toraBlock = item.tag
    node.addEventListener('click', e => {
      if (!visible() || e.ctrlKey || e.metaKey || e.altKey || e.shiftKey) return
      if (e.target !== node && e.target.closest('button,summary,input,select,textarea,a.kd-anchor,.tc-row')) return
      if (node.ownerDocument.getSelection()?.toString()) return
      e.preventDefault()
      e.stopPropagation()
      begin(item, e)
    })
    node.addEventListener('keydown', e => {
      if (visible() && e.target === node && e.key === 'Enter') {
        e.preventDefault()
        begin(item)
      }
    })
  }
  function attach(frame, value, blocks) {
    const d = frame.contentDocument
    const content = d.getElementById('kd-content')
    const nodes = Array.from(content.children)
    const items = []
    function tool(text) {
      const button = d.createElement('button')
      button.className = 'tora-extra'
      button.type = 'button'
      button.textContent = text
      return button
    }
    for (const block of blocks) {
      let node
      if (block.tag === 'h1') node = d.querySelector('.kd-page-head h1')
      else if (block.index !== undefined) {
        node = nodes[block.index]
        const tag = node?.localName
        if (tag !== block.tag && !(block.tag === 'table' && node?.matches('.kd-table')) &&
          !(block.tag === 'pre' && node?.matches('.kd-code'))) continue
      } else {
        node = tool(block.tag === 'yaml' ? '문서 설정' : 'Markdown 원본')
        d.querySelector('.kd-page-head').before(node)
      }
      if (node) items.push({ ...block, node })
    }
    const add = tool('＋  문단 추가')
    content.after(add)
    items.push({ append: true, node: add, tag: 'p', start: value.length, end: value.length })
    page = { document: d, value, items }
    for (const item of items) bind(item)
    mark()
  }
  return { attach, clear, setMode, finish, focus, editing: () => Boolean(edit), history }
}
