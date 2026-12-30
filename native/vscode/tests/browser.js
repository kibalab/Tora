
// Minimal VS Code API fixture for exercising the packed extension in
// headless Chromium. The desktop extension-host test uses the real API.
const called = new Map()
let provider, onChange, diagnostics = []
class Uri {
  constructor(path) { this.scheme = 'file'; this.path = this.fsPath = path }
  static joinPath(uri, ...segments) { return new Uri([uri.path, ...segments].join('/')) }
  static file(file) { return new Uri(file) }
  toString() { return 'file://' + this.path }
}
class Range {
  constructor(start, col, line, end) {
    this.start = typeof start === 'number' ? {line:start,character:col} : start
    this.end = typeof col === 'number' ? {line,character:end} : col
  }
}
const root = new Uri('/project')
const index = Uri.joinPath(root, 'docs', 'index.md')
const encoder = new TextEncoder()
const disk = new Map([
  ['/project/docs/index.md', encoder.encode('# Original\n')],
  ['/project/tora.yml', encoder.encode('axes: {os: {options: {windows: {label: Windows}, mac: {label: macOS}}}}')],
  ['/extension/tora_vscode.wasm', globalThis.fixtureWasm],
])
let lines = [], version = 0
const doc = {
  uri: index, get version() { return version }, get lineCount() { return lines.length },
  getText: () => lines.join('\n'),
  lineAt: (i) => ({text:lines[i], range:new Range(i, 0, i, lines[i].length)}),
}
const setText = (source) => { lines = source.split('\n'); version++; onChange?.({ document: doc }) }
setText('# Original')
const editor = {
  document:doc, edit: (action) => { action({replace(_,source) {setText(source)}}); return true },
}
const noop = () => ({dispose(){}})
const api = {
  Uri, Range, tasks: {}, FileType: {File:1,Directory:2,SymbolicLink:64}, CompletionItemKind:{}, DiagnosticSeverity:{Error:0},
  Position:class { constructor(line, character) { Object.assign(this,{line,character}) } },
  CompletionItem:class { constructor(label) { this.label=label } }, SnippetString:class {},
  Diagnostic:class { constructor(range,message) { Object.assign(this,{range,message}) } },
  workspace: {
    isTrusted:false, workspaceFolders:[{uri:root}], textDocuments:[doc],
    getWorkspaceFolder:() => ({uri:root}),
    getConfiguration:() => ({inspect:() => ({})}),
    openTextDocument:() => doc,
    onDidOpenTextDocument:noop, onDidCloseTextDocument:noop, onDidSaveTextDocument:noop,
    onDidChangeWorkspaceFolders:noop, onDidChangeTextDocument:fn => {onChange=fn;return noop()},
    createFileSystemWatcher:() => ({onDidChange:noop,onDidCreate:noop,onDidDelete:noop}),
    fs:{
      stat:async ({path}) => {
        if (path === '/project/docs') return {type:2}
        if (disk.has(path)) return {type:1,size:disk.get(path).length}
        throw Error('Not found')
      },
      readDirectory:async () => [['index.md',1],['linked.md',65]],
      readFile:async ({path}) => {
        if (!disk.has(path)) throw Error('Read outside project: '+path)
        return disk.get(path)
      },
    },
  },
  window:{
    createOutputChannel:() => ({appendLine:console.log,show:noop}),showErrorMessage:(m)=>{throw Error(m)},showStatusBarMessage:noop, activeTextEditor:editor, showTextDocument:() => editor,
    onDidChangeActiveTextEditor:noop,
  },
  languages:{
    createDiagnosticCollection:() => ({clear(){diagnostics=[]},set(entries){diagnostics=entries[0][1]}}),
    registerCompletionItemProvider:(_,candidate) => {provider=candidate;return noop()},
    getDiagnostics:() => diagnostics,
  },
  commands:{
    getCommands:() => Array.from(called.keys()),
    registerCommand(key, fn){called.set(key,fn); return noop()},
    async executeCommand(key, uri, pos) {
      if (key === 'vscode.executeCompletionItemProvider') {
        return {items:await provider.provideCompletionItems(doc,pos,{isCancellationRequested:false})}
      }
      if (key === 'workbench.action.files.revert') setText('# Original')
    },
  },
}
const require = (key) => {
  if (key !== 'vscode') throw Error('Unexpected import: ' + key)
  return api
}
const context = {extensionUri:new Uri('/extension'),globalStorageUri:new Uri('/storage'),subscriptions:[]}
const extension = {}, test = {}
// EXTENSION_ENTRY
await extension.activate(context)
if (context.subscriptions.length || called.size) throw Error('Activated without trust')
api.workspace.isTrusted = true
api.extensions = {getExtension:() => ({activate:() => extension.activate(context)})}
// EXTENSION_HOST
await test.run()
// Verify argument boundaries and lifecycle without invoking a shell.
// The companion native test starts a real CLI and checks its HTTP endpoint.
const errors = diagnostics.length
api.workspace.fs.createDirectory = noop
api.workspace.fs.delete = async (uri) => {disk.delete(uri.path)}
api.workspace.getConfiguration = () => ({inspect:(key) => ({
  globalValue: key === 'cliPath' ? '/app/bin/tora' : false,
  workspaceValue: '/project/tora',
})})
disk.set('/app/bin/tora',new Uint8Array(1))
api.ProcessExecution = class {constructor(file,args,options){Object.assign(this,{file,args,options})}}
api.Task = class {constructor(definition,scope,title,label,launch){Object.assign(this,{definition,launch})}}
api.TaskScope = api.TaskRevealKind = api.TaskPanelKind = {}
let onExit, stopped = false, launches = []
Object.assign(api.tasks, {
  onDidEndTaskProcess(fn){onExit=fn;return noop()}, onDidEndTask:noop,
  async executeTask(task){
    const {file,args,options} = task.launch
    if (file !== '/app/bin/tora' || options.cwd !== '/storage') throw Error('Untrusted command origin')
    launches.push(args)
    const execution = {task,terminate(){stopped=true;onExit({execution,exitCode:0})}}
    if (args[0] === 'check') setTimeout(() => onExit({execution,exitCode:0}),1)
    else disk.set(options.env.TORA_EDITOR_READY_FILE,encoder.encode('http://127.0.0.1:12345/.tora/edit?file=docs%2Findex%2Emd'))
    return execution
  },
})
if (!await called.get('tora.checkProject')()) throw Error('Check failed')
const url=await called.get('tora.editProject')()
if (url !== 'http://127.0.0.1:12345/.tora/edit?file=docs%2Findex.md') throw Error('Editor URL: ' + url)
await called.get('tora.stopEditor')()
if(!stopped) throw Error('Editor was not shut down')
if(JSON.stringify(launches) !== JSON.stringify([['check','/project'],['edit','/project','--port','0','--file','docs/index.md']])) throw Error('Unexpected CLI arguments')
return {commands:called.size,issues:errors}
