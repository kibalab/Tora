let connection

function database() {
  return connection ??= new Promise((resolve, reject) => {
    const request = indexedDB.open('tora-studio', 1)
    request.onupgradeneeded = () => {
      for (const name of ['workspaces', 'sources', 'settings'])
        request.result.createObjectStore(name)
    }
    request.onerror = () => reject(request.error)
    request.onsuccess = () => {
      const db = request.result
      db.onversionchange = () => { db.close(); connection = undefined }
      resolve(db)
    }
  })
}

// Within a transaction we only await IndexedDB requests, never compilation
// setup, network or timers. Read/check/write is atomic even across tabs.
async function transact(mode, task) {
  const db = await database()
  const tx = db.transaction(['workspaces', 'sources', 'settings'], mode)
  const done = new Promise((resolve, reject) => {
    tx.oncomplete = () => resolve()
    tx.onabort = () => reject(tx.error)
  })
  try {
    const result = await task(tx)
    await done
    return result
  } catch (error) {
    try { tx.abort() } catch {}
    await done.catch(() => {})
    throw error
  }
}
const read = req => new Promise((resolve, reject) => {
  req.onsuccess = () => resolve(req.result)
  req.onerror = () => reject(req.error)
})
const missing = () => Object.assign(Error('프로젝트를 찾을 수 없습니다. 보관함을 다시 열어 주세요.'), {status: 409})

// Every tab has its own selection. Opening a different project in another
// tab must never redirect a pending save to a different workspace.
let current
async function catalog(action, id, initial) {
  const result = await transact(action === 'workspaces' ? 'readonly' : 'readwrite', async tx => {
    const workspaces = tx.objectStore('workspaces')
    const sources = tx.objectStore('sources')
    const settings = tx.objectStore('settings')
    let active = current ?? (await read(settings.get('last'))) ?? ''
    if (initial) {
      workspaces.add(initial.info, initial.info.id)
      sources.add(initial.files, initial.info.id)
      active = initial.info.id
      settings.put(active, 'last')
    } else if (action === 'open' || action === 'remove') {
      if (typeof id !== 'string' || !await read(workspaces.get(id))) throw missing()
      if (action === 'open') {
        active = id
        settings.put(id, 'last')
      } else {
        workspaces.delete(id)
        sources.delete(id)
        if (active === id) active = ''
        if (await read(settings.get('last')) === id) settings.delete('last')
      }
    }
    const rows = await read(workspaces.getAll())
    rows.sort((a, b) => b.updated - a.updated || a.title.localeCompare(b.title))
    if (!rows.some(row => row.id === active)) active = ''
    return { active, workspaces: rows }
  })
  current = result.active
  return result
}

function edit(write, command) {
  return transact(write ? 'readwrite' : 'readonly', async tx => {
    const workspace = tx.objectStore('workspaces')
    const sources = tx.objectStore('sources')
    const id = current
    if (!id) throw missing()
    const info = await read(workspace.get(id))
    if (!info) throw missing()
    const files = await read(sources.get(id))
    if (!files) throw missing()
    const change = command(info, files)
    if (write && change.files) {
      sources.put(change.files, id)
      workspace.put({ ...info, updated: Date.now() }, id)
    }
    return change.result
  })
}
