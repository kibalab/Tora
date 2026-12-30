// Run with VS Code's --extensionTestsPath against a temporary create --template desktop project.
// All edits stay in a temporary document buffer.
const assert = {
  ok(value, message) { if (!value) throw Error(message || 'Assertion failed') },
  equal(actual, expected) { this.ok(actual === expected, 'Expected ' + expected + ', got ' + actual) },
  deepEqual(actual, expected) { this.equal(JSON.stringify(actual), JSON.stringify(expected)) },
  match(actual, pattern) { this.ok(pattern.test(actual), 'Unexpected result ' + actual) },
  fail(message) { throw Error(message) },
}
const vscode = require('vscode')

exports.run = async function () {
  assert.ok(vscode.workspace.isTrusted, 'Run this test in a trusted disposable Tora workspace.')
  const extension = vscode.extensions.getExtension('kibalab.tora')
  assert.ok(extension)
  await extension.activate()
  const commands = await vscode.commands.getCommands()
  for (const name of ['checkProject', 'editProject', 'stopEditor'])
    assert.ok(commands.includes('tora.' + name), 'Missing command tora.' + name)

  const root = vscode.workspace.workspaceFolders[0].uri
  const file = vscode.Uri.joinPath(root, 'docs', 'index.md')
  const doc = await vscode.workspace.openTextDocument(file)
  const editor = await vscode.window.showTextDocument(doc)
  async function complete(source) {
    const end = doc.lineAt(doc.lineCount - 1).range.end
    assert.ok(await editor.edit((edit) => edit.replace(new vscode.Range(new vscode.Position(0, 0), end), source)))
    const pos = doc.lineAt(doc.lineCount - 1).range.end
    const result = await vscode.commands.executeCommand('vscode.executeCompletionItemProvider', file, pos)
    return result.items.filter((item) => item.detail?.startsWith('Tora')).map((item) => item.label)
  }
  try {
    assert.ok((await complete('---\ndes')).includes('description'))
    assert.ok((await complete('# Title\n:::')).includes(':::choice os'))
    assert.ok((await complete('# Title\n:::choice os\n::case ')).includes('windows'))
    assert.ok((await complete('# Title\n[Link](')).includes('./index.md'))
    assert.ok((await complete('# Title\n## Anchor {#section}\n[A](#')).includes('section'))
    await complete('# Title\n[Broken](missing.md)\n:::choice os required\n::case windows\nHello\n:::')
    let found = []
    for (let i = 0; i < 50; i++) {
      found = vscode.languages.getDiagnostics(file).filter((d) => d.source === 'Tora')
      if (found.length === 2) break
      await new Promise((resolve) => setTimeout(resolve, 100))
    }
    assert.deepEqual(found.map((d) => d.range.start.line).sort(), [1, 5])
    console.log('Tora extension host passed')
  } finally {
    await vscode.commands.executeCommand('workbench.action.files.revert')
  }
  if (vscode.workspace.getConfiguration('tora').inspect('cliPath').globalValue) {
    assert.equal(vscode.workspace.getConfiguration('tora').inspect('openEditorInBrowser').globalValue, false)
    assert.equal(await vscode.commands.executeCommand('tora.checkProject'), true)
    const url = await vscode.commands.executeCommand('tora.editProject')
    try {
      assert.match(url, /^http:\/\/127\.0\.0\.1:\d+\/\.tora\/edit\?file=docs%2Findex\.md$/)
      const response = await fetch(url)
      assert.equal(response.status, 200)
      assert.match(await response.text(), /Tora/)
    } finally {
      await vscode.commands.executeCommand('tora.stopEditor')
    }
    for (let i = 0; i < 50; i++) {
      if (!await fetch(url).catch(() => false)) {
        console.log('Tora CLI check, editor HTTP and shutdown passed')
        return
      }
      await new Promise((resolve) => setTimeout(resolve, 100))
    }
    assert.fail('The editor is still reachable after stopEditor')
  }
}
