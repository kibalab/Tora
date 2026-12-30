// Only served by the local authoring server. The release HTML is unchanged.
;(() => {
  const revision = document.currentScript.dataset.revision
  const key = 'tora:dev:scroll:' + location.pathname
  let notice
  const events = new EventSource('/.tora/events')
  function show(text) {
    if (!notice) {
      notice = document.createElement('aside')
      notice.setAttribute('role', 'alert')
      notice.style.cssText =
        'position:fixed;bottom:16px;left:16px;z-index:9999;max-width:min(680px,calc(100vw - 64px));max-height:38vh;overflow:auto;white-space:pre-wrap;overflow-wrap:anywhere;background:#252934;color:#fff;padding:12px 16px;border-radius:8px;border-left:4px solid #ffbc64;font:14px/1.6 system-ui;box-shadow:0 3px 20px #10141c30'
      document.body.append(notice)
    }
    notice.textContent = text
  }
  events.onmessage = (event) => {
    const { current, error } = JSON.parse(event.data)
    if (error) {
      show('Tora · ' + error)
      return
    }
    if (current !== revision) {
      events.close()
      try {
        sessionStorage.setItem(key, String(scrollY))
      } catch {}
      location.reload()
    } else if (notice) {
      notice.remove()
      notice = null
    }
  }
  events.onerror = () => show('Tora · 미리보기 서버에 다시 연결하는 중…')
  addEventListener('load', () => {
    try {
      const y = sessionStorage.getItem(key)
      sessionStorage.removeItem(key)
      if (y !== null) requestAnimationFrame(() => scrollTo({ top: Number(y), behavior: 'instant' }))
    } catch {}
  })
  addEventListener('pagehide', () => events.close())
  addEventListener('pageshow', (e) => {
    if (e.persisted) location.reload()
  })
})()
