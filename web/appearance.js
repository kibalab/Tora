try {
  const t = localStorage.getItem('tora:theme')
  if (t === 'light' || t === 'dark') document.documentElement.dataset.theme = t
} catch {}
