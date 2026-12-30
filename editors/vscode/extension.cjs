'use strict'

// VS Code supplies workspace files, notifications and task execution. All
// language features run in the same Rust parser as the compiler.
const vscode = require('vscode')
const { workspace, languages, commands, window, FileType, Uri, tasks } = vscode
const fs = workspace.fs
const decoder = new TextDecoder()
const encoder = new TextEncoder()
const fileLimit = 512 * 1024
const isPage = (path) => /\.mdx?$/.test(path)
const relevant = (doc) => doc?.uri.scheme === 'file' && (isPage(doc.uri.path) || doc.uri.path.endsWith('/tora.yml'))
const setContext = (key, value) => commands.executeCommand('setContext', 'tora.' + key, value)
const exclude = (name) => name.startsWith('.') || name === 'node_modules' || /[\\/]/.test(name)
const stat = async (file) => { try { return await fs.stat(file) } catch { return undefined } }

async function loadParser(context) {
  const bytes = await fs.readFile(Uri.joinPath(context.extensionUri, 'tora_vscode.wasm'))
  const { instance: { exports: engine } } = await WebAssembly.instantiate(bytes, {})
  return (request) => {
    const bytes = encoder.encode(JSON.stringify(request))
    const input = engine.tora_input(bytes.length)
    if (!input) throw Error('Tora · 언어 분석 입력 크기 한도를 초과했습니다.')
    new Uint8Array(engine.memory.buffer, input, bytes.length).set(bytes)
    const output = engine.tora_run()
    const value = JSON.parse(decoder.decode(new Uint8Array(engine.memory.buffer, output, engine.tora_length())))
    if (value?.error) throw Error(value.error)
    return value
  }
}

function relative(base, uri) {
  if (base.scheme !== uri.scheme || base.authority !== uri.authority) return
  const prefix = base.path.replace(/\/?$/, '/')
  const windows = /^\/[a-z]:\//i.test(prefix)
  const actual = uri.path.slice(0, prefix.length)
  if (windows ? actual.toLowerCase() !== prefix.toLowerCase() : actual !== prefix) return
  const name = uri.path.slice(prefix.length)
  if (name && !name.split('/').some(exclude)) return name
}

// Do not follow a link inside the workspace, even when it's an ancestor
// of an open page. Reading the document's own unsaved text is safe.
async function projectFor(doc, parse) {
  if (!workspace.isTrusted || !relevant(doc)) return
  const base = workspace.getWorkspaceFolder(doc.uri)?.uri
  if (base?.scheme !== 'file') return
  const path = relative(base, doc.uri)
  if (!path) return
  const location = parse({ action: 'locate', path })
  if (!location) return
  const root = location.root ? Uri.joinPath(base, location.root) : base
  const folder = Uri.joinPath(base, location.folder)
  const settings = Uri.joinPath(root, 'tora.yml')
  let current = base
  for (const part of path.split('/').slice(0, -1)) {
    current = Uri.joinPath(current, part)
    if ((await stat(current))?.type !== FileType.Directory) return
  }
  const own = await stat(doc.uri)
  if (own && own.type !== FileType.File) return
  if (location.file && (await stat(settings))?.type !== FileType.File) {
    const docs = Uri.joinPath(root, 'docs')
    if ((await stat(docs))?.type !== FileType.Directory ||
        (await stat(Uri.joinPath(docs, 'index.md')))?.type !== FileType.File) return
  }
  return { root, folder, settings, file: location.file }
}

async function read(file, limit = fileLimit) {
  const info = await stat(file)
  if (info?.type !== FileType.File || info.size > limit) return
  try {
    const bytes = await fs.readFile(file)
    if (bytes.length <= limit) return decoder.decode(bytes)
  } catch { /* A deleted file will be removed on the next scan. */ }
}

const summary = ({ title, anchors }) => ({ title, anchors })
async function scanProject({ folder, settings }, parse) {
  const config = await read(settings) ?? ''
  const pages = Object.create(null), files = Object.create(null)
  const pending = [folder]
  let partial = false, count = 0, parsed = 0, remaining = 8 * 1024 * 1024
  while (pending.length) {
    const dir = pending.pop()
    if ((await stat(dir))?.type !== FileType.Directory) continue
    let entries
    try { entries = await fs.readDirectory(dir) } catch { partial = true; continue }
    for (const [name, type] of entries) {
      if (exclude(name) || type & FileType.SymbolicLink) continue
      if (++count > 5000) return { config, pages, files, partial: true }
      const uri = Uri.joinPath(dir, name)
      if (type === FileType.Directory) { pending.push(uri); continue }
      if (type !== FileType.File) continue
      const file = relative(folder, uri)
      if (!file) continue
      files[file] = true
      if (!isPage(file)) continue
      if (parsed++ >= 500 || remaining <= 0) { partial = true; continue }
      const text = await read(uri, Math.min(remaining, fileLimit))
      if (text === undefined) { pages[file] = null; continue }
      remaining -= encoder.encode(text).length
      pages[file] = summary(parse({ action: 'parse', file, text }))
    }
  }
  return { config, pages, files, partial }
}

function overlay(snapshot, { folder, settings }, buffers, parse) {
  const text = buffers.find(({ uri }) => uri.toString() === settings.toString())?.text ?? snapshot.config
  const { axes, issues, languages, snippetRoots, components } = parse({ action: 'config', text })
  const pages = Object.assign(Object.create(null), snapshot.pages)
  const files = Object.assign(Object.create(null), snapshot.files)
  const open = new Map()
  for (const { uri, text } of buffers) {
    const file = relative(folder, uri)
    if (!file || !isPage(file)) continue
    const page = parse({ action: 'parse', file, text, axes, components })
    pages[file] = summary(page)
    files[file] = true
    open.set(uri.toString(), page)
  }
  return { pages, files, partial: snapshot.partial, axes, languages, snippetRoots, components, issues, open }
}

function diagnostic(doc, issue) {
  const n = Math.max(0, Math.min(issue.line, doc.lineCount - 1))
  const line = doc.lineAt(n)
  const start = issue.href ? line.text.indexOf(issue.href) : -1
  const range = start < 0 ? line.range : new vscode.Range(n, start, n, start + issue.href.length)
  const value = new vscode.Diagnostic(range, issue.message, vscode.DiagnosticSeverity.Error)
  value.source = 'Tora'
  return value
}

function editing(context, output, parse) {
  const collection = languages.createDiagnosticCollection('Tora')
  const snapshots = new Map(), indexes = new Map()
  let timer, generation = 0

  async function indexFor(project) {
    const key = project.folder.toString()
    if (!snapshots.has(key)) snapshots.set(key, scanProject(project, parse))
    if (!indexes.has(key)) {
      const buffers = workspace.textDocuments.filter(relevant)
        .map((doc) => ({ uri: doc.uri, text: doc.getText() }))
        .filter(({ text }) => text.length <= fileLimit && encoder.encode(text).length <= fileLimit)
      indexes.set(key, snapshots.get(key).then((base) => overlay(base, project, buffers, parse)))
    }
    return indexes.get(key)
  }

  async function refresh(id) {
    const entries = []
    let inProject = false
    for (const doc of workspace.textDocuments.filter(relevant)) {
      const project = await projectFor(doc, parse)
      if (!project || id !== generation) continue
      if (window.activeTextEditor?.document === doc) inProject = true
      const index = await indexFor(project)
      const page = index.open.get(doc.uri.toString())
      const { pages, files, partial } = index
      const issues = page ? parse({ action: 'diagnose', page, pages, files, partial, languages: index.languages, snippetRoots: index.snippetRoots }) : project.file ? [] : index.issues
      entries.push([doc.uri, issues.slice(0, 100).map((issue) => diagnostic(doc, issue))])
    }
    if (id !== generation) return
    collection.clear()
    collection.set(entries)
    await setContext('inProject', inProject)
  }

  function schedule(disk = false) {
    indexes.clear()
    if (disk) snapshots.clear()
    const id = ++generation
    clearTimeout(timer)
    timer = setTimeout(() => refresh(id).catch((err) => output.appendLine(err.message)), 220)
  }
  const watcher = workspace.createFileSystemWatcher('**/{tora.yml,docs/**,translations/*/**}')
  const changed = (uri) => {
    if (uri.scheme === 'file' && !uri.path.split('/').includes('node_modules')) schedule(true)
  }
  context.subscriptions.push(
    collection, watcher, watcher.onDidChange(changed), watcher.onDidCreate(changed), watcher.onDidDelete(changed),
    workspace.onDidOpenTextDocument((doc) => { if (relevant(doc)) schedule() }),
    workspace.onDidCloseTextDocument((doc) => { if (relevant(doc)) schedule() }),
    workspace.onDidChangeTextDocument(({ document }) => { if (relevant(document)) schedule() }),
    workspace.onDidSaveTextDocument((doc) => { if (relevant(doc)) schedule(true) }),
    workspace.onDidChangeWorkspaceFolders(() => schedule(true)),
    window.onDidChangeActiveTextEditor(() => schedule()),
    languages.registerCompletionItemProvider({ scheme: 'file', pattern: '**/*.{md,mdx}' }, {
      async provideCompletionItems(doc, pos, token) {
        const version = doc.version
        const project = await projectFor(doc, parse)
        if (!project || token.isCancellationRequested) return
        const index = await indexFor(project)
        const page = index.open.get(doc.uri.toString())
        if (!page || token.isCancellationRequested || doc.version !== version) return
        const { axes, pages, files } = index
        const before = doc.lineAt(pos.line).text.slice(0, pos.character)
        const suggestions = parse({ action: 'complete', row: pos.line, before, page, axes, pages, files, components: index.components, languages: index.languages })
        return suggestions.map(({ label, detail, kind, snippet, insert, replace }) => {
          const item = new vscode.CompletionItem(label, vscode.CompletionItemKind[kind])
          item.detail = 'Tora · ' + detail
          item.range = new vscode.Range(pos.line, pos.character - replace, pos.line, pos.character)
          item.insertText = snippet ? new vscode.SnippetString(insert) : insert ?? label
          if (insert?.endsWith(' ') && kind === 'Keyword') {
            item.command = { command: 'editor.action.triggerSuggest', title: '다음 항목' }
          }
          return item
        })
      },
    }, ':', ' ', '#', '(', '/', '.', '-'),
    { dispose() { ++generation; clearTimeout(timer) } },
  )
  schedule()
}

const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms))

// Launch the trusted executable directly. ProcessExecution passes a list of
// arguments, keeping project-supplied paths out of the shell command line.
function cliCommands(context, output, parse) {
  let editor, checking, disposed = false, serial = 0
  function stop() {
    if (!editor) return
    editor.stopped = true
    editor.execution?.terminate()
    editor = undefined
    void setContext('editorRunning', false)
  }

  async function run(edit) {
    const doc = window.activeTextEditor?.document
    const project = await projectFor(doc, parse)
    if (!project) return window.showWarningMessage('Tora의 Markdown 문서나 tora.yml을 먼저 여세요.')
    const config = workspace.getConfiguration('tora')
    const path = config.inspect('cliPath')?.globalValue
    const open = config.inspect('openEditorInBrowser')?.globalValue !== false
    if (path && (!/^(?:[a-zA-Z]:[\\/]|\/)/.test(path) || (await stat(Uri.file(path)))?.type !== FileType.File)) {
      throw Error('tora.cliPath에는 Tora CLI 실행 파일의 절대 경로를 지정하세요.')
    }
    const storage = context.globalStorageUri
    await fs.createDirectory(storage)
    if (disposed || !workspace.isTrusted) return
    if (checking && !edit) return checking.result
    if (edit) stop()

    const id = globalThis.crypto?.randomUUID?.() ?? (Date.now().toString(36) + '-' + ++serial)
    const ready = Uri.joinPath(storage, 'editor-' + id + '.txt')
    const file = project.file ? relative(project.root, doc.uri) : ''
    const args = [edit ? 'edit' : 'check', project.root.fsPath]
    if (edit) args.push('--port', '0', ...(file ? ['--file', file] : []))
    if (file.endsWith('.mdx')) args.push('--mdx')
    const launch = new vscode.ProcessExecution(path || 'tora', args, {
      cwd: storage.fsPath,
      env: { TORA_EDITOR_READY_FILE: edit ? ready.fsPath : '' },
    })
    const task = new vscode.Task({ type: 'tora', id }, vscode.TaskScope.Workspace,
      edit ? '브라우저에서 편집' : '프로젝트 검사', 'Tora', launch)
    task.presentationOptions = { reveal: edit && open ? vscode.TaskRevealKind.Silent : vscode.TaskRevealKind.Always,
      focus: false, panel: vscode.TaskPanelKind.Dedicated, clear: true }
    output.appendLine('Tora · ' + args[0] + ' · ' + args[1])
    let finish
    const job = { result: new Promise((resolve) => { finish = resolve }) }
    if (edit) {
      editor = job
      void setContext('editorRunning', true)
    } else checking = job

    function ended(code) {
      if (job.ended) return
      job.ended = true
      exit.dispose()
      close.dispose()
      finish(!edit && code === 0)
      if (disposed || job.stopped) return
      if (edit && editor === job) {
        editor = undefined
        void setContext('editorRunning', false)
      } else if (!edit) checking = undefined
      if (!edit) output.appendLine(code === 0 ? '프로젝트 검사 완료' : '검사 오류 · 작업 터미널을 확인하세요.')
      if (code !== 0 && (!edit || !job.ready)) {
        void window.showErrorMessage('Tora 명령을 실행하지 못했습니다. 작업 터미널과 tora.cliPath 설정을 확인하세요.')
      } else if (!edit) void window.setStatusBarMessage('Tora · 프로젝트 검사 완료', 4000)
    }
    const owns = (execution) => execution === job.execution || execution.task.definition.id === id
    const exit = tasks.onDidEndTaskProcess(({ execution, exitCode }) => {
      if (owns(execution)) ended(exitCode)
    })
    const close = tasks.onDidEndTask(({ execution }) => {
      if (owns(execution)) setTimeout(() => ended(undefined), 150)
    })
    try {
      job.execution = await tasks.executeTask(task)
      if (disposed || job.stopped) job.execution.terminate()
      if (!edit) return job.result
      const deadline = Date.now() + 30000
      while (!disposed && !job.stopped && !job.ended && Date.now() < deadline) {
        const text = await read(ready, 8192)
        if (text) {
          const address = parse({ action: 'address', message: text })
          if (!address) throw Error('편집 서버의 주소가 올바르지 않습니다.')
          if (disposed || editor !== job) return false
          const url = address + (file ? '?file=' + encodeURIComponent(file) : '')
          job.ready = true
          output.appendLine(url)
          if (!open || !await vscode.env.openExternal(Uri.parse(url))) output.show(true)
          return url
        }
        await delay(100)
      }
      if (editor === job) throw Error('로컬 편집 서버의 주소를 확인하지 못했습니다.')
      return false
    } catch (error) {
      job.execution?.terminate()
      ended(undefined)
      output.appendLine(error.message)
      output.show(true)
      return false
    } finally {
      if (edit) {
        try { await fs.delete(ready) } catch { /* It may not have started. */ }
      }
    }
  }
  const start = (edit) => run(edit).catch((error) => window.showErrorMessage(error.message))
  context.subscriptions.push(
    commands.registerCommand('tora.checkProject', () => start(false)),
    commands.registerCommand('tora.editProject', () => start(true)),
    commands.registerCommand('tora.stopEditor', stop),
    { dispose() { disposed = true; stop(); checking?.execution?.terminate() } },
  )
}

exports.activate = async function (context) {
  if (!workspace.isTrusted) return
  const output = window.createOutputChannel('Tora')
  context.subscriptions.push(output)
  const parse = await loadParser(context)
  editing(context, output, parse)
  cliCommands(context, output, parse)
}
