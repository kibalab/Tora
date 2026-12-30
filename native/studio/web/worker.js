// Only browser APIs live here. Commands carry their own workspace, never
// native filenames or a server URL. All document operations use the same
// Rust routines as Reader, Editor and the CLI.
const base = new URL('./', self.location.href).pathname
const encoder = new TextEncoder()
const decoder = new TextDecoder('utf-8', { fatal: true })
let modulePromise
const uniqueID = () => crypto.randomUUID?.() ?? Array.from(crypto.getRandomValues(new Uint8Array(16)),
  b => b.toString(16).padStart(2, '0')).join('')

async function loadEngine() {
  const module = new URL('studio.wasm', self.location.href)
  const response = await fetch(module, { mode: 'same-origin' })
  if (!response.ok) throw Error('편집기를 불러올 수 없습니다. 페이지를 다시 불러오세요.')
  const { instance } = await WebAssembly.instantiateStreaming(response, {})
  return instance.exports
}

// Serialized requests share one WASM buffer. Text metadata is followed by
// opaque bytes, so neither file contents nor ZIPs expand into JSON arrays.
function invoke(engine, command, name = '', files = []) {
  const sizes = files.map(([path, bytes]) => [path, bytes.length])
  const header = encoder.encode(JSON.stringify({ command, base, name, sizes }))
  const size = 4 + header.length + sizes.reduce((n, [, length]) => n + length, 0)
  const ptr = engine.tora_input(size)
  if (!ptr) throw Error('프로젝트 크기를 확인하세요.')
  const input = new Uint8Array(engine.memory.buffer, ptr, size)
  new DataView(input.buffer, ptr, 4).setUint32(0, header.length, true)
  input.set(header, 4)
  let pos = header.length + 4
  for (const [, bytes] of files) {
    input.set(bytes, pos)
    pos += bytes.length
  }
  const output = engine.tora_run()
  const buffer = new Uint8Array(engine.memory.buffer, output, engine.tora_length())
  const length = new DataView(buffer.buffer, output, 4).getUint32(0, true)
  const state = JSON.parse(decoder.decode(buffer.subarray(4, 4 + length)))
  if (state.error) throw Object.assign(Error(state.error), { status: state.status })
  pos = 4 + length
  if (state.archive) state.result.bytes = buffer.slice(pos)
  if (state.sizes) {
    state.files = state.sizes.map(([path, length]) => {
      const bytes = buffer.slice(pos, pos + length)
      pos += length
      return [path, bytes]
    })
  }
  return state
}

async function execute(action, data) {
  // Finish WASM loading before opening an IndexedDB transaction. Commands
  // execute synchronously once inside edit(), preventing cross-tab races.
  modulePromise ??= loadEngine().catch(e => {
    modulePromise = undefined
    throw e
  })
  const engine = await modulePromise
  const command = { ...data, action }
  if (['workspaces', 'start', 'open', 'remove'].includes(action)) {
    const reply = invoke(engine, command)
    const initial = action === 'start' ? {
      info: { ...reply.result.info, id: uniqueID(), updated: Date.now() },
      files: reply.files
    } : undefined
    return { ...await catalog(action, data.id, initial), templates: reply.result.templates }
  }
  const write = ['save', 'create', 'project', 'review', 'translate', 'locale-add'].includes(action)
  return edit(write, (info, files) => invoke(engine, command, info.title, files))
}

let queue = Promise.resolve()
self.onmessage = ({ data: { id, action, data } }) => {
  queue = queue.then(async () => {
    try {
      const result = await execute(action, data)
      self.postMessage({ id, result }, result.bytes ? [result.bytes.buffer] : [])
    } catch (error) {
      if (error instanceof WebAssembly.RuntimeError) modulePromise = undefined
      const message = error instanceof DOMException
        ? error.name === 'QuotaExceededError'
          ? '저장 공간이 부족합니다. ZIP을 다운로드한 뒤 브라우저 저장 공간을 확인하세요.'
          : '브라우저의 사이트 데이터 저장 권한과 남은 공간을 확인하세요.'
        : String(error.message || error).slice(0, 1800)
      self.postMessage({ id, error: message, status: error.status || 422 })
    }
  })
}
