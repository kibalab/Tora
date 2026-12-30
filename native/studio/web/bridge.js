// One dedicated worker per tab. No document text is posted to the host.
const workerURL = new URL('studio-worker.js', document.currentScript.src)
const waiting = new Map()
let worker, sequence = 0

function connect() {
  const next = new Worker(workerURL, { type: 'module', name: 'tora-studio' })
  next.onmessage = ({ data }) => {
    const pending = waiting.get(data.id)
    if (!pending) return
    waiting.delete(data.id)
    if (data.error) pending.reject(Object.assign(Error(data.error), { status: data.status }))
    else pending.resolve(data.result)
  }
  next.onerror = next.onmessageerror = () => {
    for (const { reject } of waiting.values())
      reject(Error('편집기를 시작하지 못했습니다. 페이지를 다시 불러오세요.'))
    waiting.clear()
    next.terminate()
    worker = undefined
  }
  return next
}

window.toraStudio = {
  async api(action, data = {}) {
    worker ??= connect()
    const id = ++sequence
    return new Promise((resolve, reject) => {
      worker.postMessage({ id, action, data })
      waiting.set(id, { resolve, reject })
    })
  },
}
