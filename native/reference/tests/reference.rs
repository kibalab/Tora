use std::{
    cell::Cell,
    fs,
    path::Path,
    time::{Duration, Instant},
};
use tempfile::{tempdir, TempDir};
use tora_reference::{generate, watch_until};

fn write(root: &Path, path: &str, body: &str) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, body).unwrap();
}
fn fixture() -> TempDir {
    let dir = tempdir().unwrap();
    write(dir.path(), "tora.yml", "title: Guide\nlocale: en\n");
    write(dir.path(), "docs/index.md", "# Start\n");
    dir
}
const OUT: &str = "docs/api.md";
fn read(root: &Path) -> String {
    fs::read_to_string(root.join(OUT)).unwrap()
}
fn build(file: &str, code: &str) -> String {
    let dir = fixture();
    write(dir.path(), file, code);
    generate(dir.path(), file, OUT, false).unwrap();
    generate(dir.path(), file, OUT, true).unwrap();
    read(dir.path())
}

#[test]
fn nested_openapi() {
    let md = build(
        "fixture.yaml",
        r###"openapi: 3.1.0
info: { title: Fixture, version: '1.0' }
paths:
  /notes/{id}:
    parameters:
      - { $ref: '#/components/parameters/Key' }
      - { name: limit, in: query, description: obsolete }
    post:
      operationId: createNote
      summary: 'New <script>bad</script> ![x](https://example.invalid)'
      description: |-
        :::snippet ./snippets/not-read.js
        :::choice os
      parameters:
        - {name: limit, in: query, schema: {type: integer, format: int32}}
        - {name: format, in: header, schema: {enum: [file, json]}}
        - {name: locale, in: cookie, schema: {type: string}}
      requestBody:
        required: true
        content:
          application/json:
            schema:
              type: object
              required: [profile]
              properties:
                profile:
                  type: object
                  properties:
                    phone: {type: [string, 'null']}
      responses:
        '201': { $ref: '#/components/responses/Created' }
        default:
          description: Failed
          content:
            text/plain: {schema: {type: string}}
components:
  parameters:
    Key: { name: id, in: path, required: true, schema: { type: string } }
  responses:
    Created:
      description: 'Saved | queued'
      content:
        application/json:
          schema: { $ref: '#/components/schemas/Entry~1Item' }
          example: { token: 'omit-this-example' }
  schemas:
    Entry/Item:
      type: object
      required: [title]
      properties:
        title: {type: string, description: 메모 제목}
        children: {type: array, items: { $ref: '#/components/schemas/Entry~1Item' }}
"###,
    );
    for expected in [
        "## POST /notes/\\{id\\} {#api-createnote}",
        "`id` | path | `string` | Required",
        "integer (int32)",
        "profile.phone",
        "Array<Entry/Item>",
        "Saved \\| queued",
        "string \\| null",
        "\\<script\\>bad",
        "\"name\":\"createNote\",\"anchor\":\"api-createnote\"",
    ] {
        assert!(md.contains(expected), "{expected}\n{md}");
    }
    assert_eq!(md.matches("## Schema").count(), 1);
    for bad in ["omit-this-example", "obsolete", "\n:::", "\n!["] {
        assert!(!md.contains(bad), "{md}");
    }
}

#[test]
fn commonjs() {
    let md = build(
        "js/entry.cjs",
        r###"throw Error('this must never run')
const secret = require('./private.cjs')
/** Send a notification.
 * @param {string} name - Recipient
 * @param {number} [count=1] How many
 * @returns {boolean} Whether sent
 * @throws {Error} Missing recipient
 * @example send('Kim')
 */
exports.send = (name, count = getSecret()) => { return secret.send(name, count) }
/** @internal */
exports.hidden = () => secret
function neverExported() {}
"###,
    );
    for expected in [
        "send(name: string, count?: number): boolean",
        "Recipient",
        "Whether sent",
        "Missing recipient",
        "send('Kim')",
    ] {
        assert!(md.contains(expected), "{md}");
    }
    for bad in [
        "neverExported",
        "must never run",
        "getSecret",
        "hidden",
        "private.cjs",
    ] {
        assert!(!md.contains(bad), "{md}");
    }
}

#[test]
fn typescript() {
    let dir = fixture();
    let root = dir.path();
    write(
        root,
        "sdk.ts",
        r###"import './do-not-follow'
export type Choice = 'on' | 'off'
/** Options */
export interface Config<T> {
  /** Enabled flags */
  value?: T | null
  apply(x: T): void
}
export enum Mode { Fast, Quiet }
export class Store<T> {
  private token = 'fake-key'
  protected close(): void {}
  #cache = 1
  /** @internal */
  erase() {}
  /** Read data. */
  async get(id: number, options = secret()): Promise<T> { throw Error('implementation') }
  cancel = (id: number): void => {}
}
function helper(name: string): string { return name }
export { helper as lookup }
export const origin: string = 'private address'
export * from './another-module'
"###,
    );
    generate(root, "sdk.ts", OUT, false).unwrap();
    let md = read(root);
    for expected in [
        "Config<T>",
        "Enabled flags",
        "Config.apply(x: T): void",
        "async Store.get(id: number, options?): Promise<T>",
        "Store.cancel(id: number): void",
        "lookup(name: string): string",
        "enum Mode",
        "const origin: string",
        "T \\| null",
        "`Fast`",
        "`Quiet`",
    ] {
        assert!(md.contains(expected), "{expected}\n{md}");
    }
    for bad in [
        "private address",
        "secret(",
        "fake-key",
        "implementation",
        "erase",
        "close",
        "helper",
        "#cache",
        "another-module",
    ] {
        assert!(!md.contains(bad), "{md}");
    }
    write(root, "sdk.ts", "export function incomplete( {");
    assert!(generate(root, "sdk.ts", OUT, false)
        .unwrap_err()
        .contains("line 1"));
    assert_eq!(read(root), md);
}
#[test]
fn unicode_and_aliases() {
    let md=build("api.ts","/** 경로 안내 🦊 */\nexport const 토라 = (id: string, ...tags: number[]): boolean => true\nexport default function read<T extends string>(name: T): T { return name }\n");
    for s in [
        "토라(id: string, ...tags: number[]): boolean",
        "경로 안내 🦊",
        "read<T extends string>(name: T): T",
    ] {
        assert!(md.contains(s), "{s}\n{md}");
    }
    let md=build("entry.cjs","function add(a,b){return a+b} const f=(x)=>x; module.exports={sum:add,f,other:(value)=>value}");
    for s in ["sum(a, b)", "f(x)", "other(value)"] {
        assert!(md.contains(s), "{md}");
    }
}

#[test]
fn python_docstrings_and_defaults() {
    let md = build(
        "fixture.py",
        r###"raise RuntimeError()
sample = """
def fake():
    pass
"""
class Adapter:
    """Desktop support."""
    @classmethod
    def send(cls, message: str, repeat: int = 1) -> bool:
        """Returns True."""
        def nested(): pass

    def _omit(self): pass

async def save(
    key: str, # identifier
    tags: list[str] = ["not-public", "more"]
) -> None:
    """저장합니다.

    :::snippet ./private.md"""
    pass

def _local(): pass
"###,
    );
    for expected in [
        "Adapter.send",
        "Desktop support.",
        "repeat: int=...",
        "async def save(key: str, tags: list[str]=...) -> None",
        "저장합니다",
    ] {
        assert!(md.contains(expected), "{md}");
    }
    for bad in [
        "_local",
        "_omit",
        "fake",
        "nested",
        "not-public",
        "RuntimeError",
        "\n:::",
    ] {
        assert!(!md.contains(bad), "{md}");
    }
    let md=build("plugin.py","class Client:\n    def __init__(self, root='secret'): pass\n    def call(self, value: str = fn('hidden', x=2)) -> int: pass");
    assert!(
        md.contains("Client.\\_\\_init\\_\\_") && !md.contains("secret") && !md.contains("hidden")
    );
}
fn spec(summary: &str) -> String {
    serde_json::json!({"openapi":"3.0.3","paths":{"/ping":{"get":{"summary":summary,"responses":{"204":{"description":"OK"}}}}}}).to_string()
}
#[test]
fn drift_and_manual_page_protection() {
    let dir = fixture();
    let root = dir.path();
    let out = "docs/nested/api.md";
    let api = |input: &str, check| generate(root, input, out, check);
    let read = || fs::read_to_string(root.join(out)).unwrap();
    write(root, "schema.json", &spec("Hello"));
    assert!(api("schema.json", true)
        .unwrap_err()
        .contains("out of date"));
    assert!(!root.join("docs/nested").exists());
    api("schema.json", false).unwrap();
    let first = read();
    api("./schema.json", true).unwrap();
    assert_eq!(read(), first);
    write(root, "schema.json", &spec("Different"));
    assert!(api("schema.json", true).is_err());
    assert_eq!(read(), first);
    write(root, out, &first.replace('\n', "\r\n"));
    api("schema.json", false).unwrap();
    let second = read();
    assert!(second.contains("Different"));
    write(root, "another.json", &spec("Unrelated"));
    assert!(api("another.json", false).unwrap_err().contains("Refusing"));
    assert_eq!(read(), second);
    let manual = second + "\nMy personal notes";
    write(root, out, &manual);
    assert!(api("schema.json", false).unwrap_err().contains("Refusing"));
    assert_eq!(read(), manual);
    assert!(generate(root, "schema.json", "docs/index.md", false)
        .unwrap_err()
        .contains("Refusing"));
    let ko = "translations/ko/api.md";
    generate(root, "schema.json", ko, false).unwrap();
    assert!(fs::read_to_string(root.join(ko)).unwrap().contains("응답"));
}

#[test]
fn reject_untrusted_or_excessive_data() {
    let dir = fixture();
    let root = dir.path();
    write(root, "module.js", "export function call() {}");
    for input in [
        "../outside.ts",
        "/outside.ts",
        "https://example.invalid/a.ts",
        "C:\\private.ts",
        "..\\outside.ts",
        "con.js",
    ] {
        assert!(generate(root, input, OUT, false)
            .unwrap_err()
            .contains("project-relative"));
    }
    for out in [
        "docs/test.mdx",
        "docs/../api.md",
        "README.md",
        "docs/Main.md:stream",
    ] {
        assert!(generate(root, "module.js", out, false).is_err());
    }
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(root, root.join("docs/linked")).unwrap();
        assert!(generate(root, "docs/linked/module.js", OUT, false)
            .unwrap_err()
            .contains("Links"));
        assert!(generate(root, "module.js", "docs/linked/api.md", false)
            .unwrap_err()
            .contains("Links"));
    }
    let reject = |input: &str, source: &str, expected: &str| {
        write(root, input, source);
        let err = generate(root, input, OUT, false).unwrap_err();
        assert!(err.contains(expected), "{input} {err}");
    };
    for pointer in [
        "file:../other.json",
        "./other.yaml",
        "https://example.invalid/x",
        "#/missing",
        "#/paths/~1test",
    ] {
        let json = serde_json::json!({"openapi":"3.1.0","paths":{"/test":{"$ref":pointer}}});
        reject("spec.json", &json.to_string(), "$ref");
    }
    reject(
        "spec.yaml",
        "openapi: 3.0.0\npaths: &a { /test: *a }",
        "alias",
    );
    reject("huge.js", &"x".repeat(1024 * 1024 + 1), "1024 KiB");
    reject(
        "empty.js",
        "const internal = 'do not export'",
        "No supported",
    );
    let many = (0..257)
        .map(|i| format!("export const item{i} = 1\n"))
        .collect::<String>();
    reject("many.ts", &many, "maximum 256");
    assert!(!root.join(OUT).exists());
}

#[test]
fn watch_replacement_recovery_and_manual_edits() {
    let dir = fixture();
    let root = dir.path();
    let from = "docs/source.json";
    let stop = Cell::new(false);
    let start = Instant::now();
    let mut step = 0;
    write(root, from, &spec("Original"));
    watch_until(
        root,
        from,
        OUT,
        || stop.get() || start.elapsed() > Duration::from_secs(15),
        |log| {
            match step {
                0 => assert!(log.unwrap().contains("generated")),
                1 => {
                    assert!(log.unwrap().contains("Watching"));
                    assert!(read(root).contains("Original"));
                    write(root, "docs/sibling.json", &spec("Ignored"));
                    let temp = tempfile::NamedTempFile::new_in(root.join("docs")).unwrap();
                    fs::write(temp.path(), spec("Replacement")).unwrap();
                    temp.persist(root.join(from)).unwrap();
                }
                2 => {
                    assert!(log.unwrap().contains("generated"));
                    assert!(read(root).contains("Replacement"));
                    write(root, from, "{");
                }
                3 => {
                    assert!(log.unwrap_err().contains("source.json"));
                    assert!(read(root).contains("Replacement"));
                    write(root, from, &spec("Recovered"));
                }
                4 => {
                    assert!(log.unwrap().contains("generated"));
                    assert!(read(root).contains("Recovered"));
                    write(root, OUT, &(read(root) + "\nManual edit"));
                    write(root, from, &spec("Do not replace"));
                }
                5 => {
                    assert!(log.unwrap_err().contains("Refusing"));
                    assert!(read(root).contains("Manual edit"));
                    stop.set(true);
                }
                _ => panic!("extra callback"),
            }
            step += 1;
        },
    )
    .unwrap();
    assert_eq!(step, 6);
}
#[test]
fn watch_cancellation_and_validation() {
    let dir = fixture();
    let root = dir.path();
    assert!(watch_until(root, "missing.ts", OUT, || false, |_| ())
        .unwrap_err()
        .contains("No such input"));
    assert!(watch_until(root, "../outside.ts", OUT, || false, |_| ())
        .unwrap_err()
        .contains("project-relative"));
    write(root, "plugin.py", "def initial(): pass");
    let stop = Cell::new(false);
    watch_until(
        root,
        "plugin.py",
        OUT,
        || stop.get(),
        |msg| {
            if msg.unwrap().contains("Watching") {
                write(root, "plugin.py", "def changed(): pass");
                stop.set(true);
            }
        },
    )
    .unwrap();
    assert!(read(root).contains("def initial()"));
}
