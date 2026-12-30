---
id: api-demo
group: Content features
order: 47
description: Turn OpenAPI examples into a form. Change the parameters or JSON body to preview cURL, JavaScript and Python code without sending a request.
aliases: [API, OpenAPI, HTTP, mock response, mock, cURL, JavaScript, Python]
apiDemo: ./snippets/api-demo.yml
symbols:
  - { kind: setting, name: apiDemo, anchor: configure }
---

# Preview API requests

In [Try it](#try), find **Add a note to a project**. Set `project` to `summer trip` and choose `true` for `notify`. In the generated URL, the space becomes `%20` and the query string appears at the end.

```text
https://example.invalid/projects/summer%20trip/notes?notify=true
```

Tora uses your input to generate code in this tab. It sends no requests. **Mock response** displays an example from the specification. The selected status stays the same as you edit the input.

## Add a preview to a page {#configure}

Save the [sample specification](#spec) as `docs/snippets/api-demo.yml` and create `docs/notes.md`. The `apiDemo` path is relative to the Markdown file. Use an OpenAPI 3.x YAML or JSON file up to 512 KiB in the same folder or a subfolder.

```md title="docs/notes.md"
---
apiDemo: ./snippets/api-demo.yml
---

# Notes API

Enter a project name and a note title to preview the request code.
```

Run `tora check`, then open the page with `tora dev`. A form appears at the bottom of the page for each operation in `paths`. The `operationId` in this example is `addNote`. Search for `addNote` or link to it from another page with `[Add a note](./notes.md#kd-api-addNote)`.

## How the specification maps to the form {#mapping}

| Specification field | What readers see |
| --- | --- |
| `in: path` in `parameters` | A required field whose value replaces `{project}` |
| `in: query` in `parameters` | A query parameter such as `notify`. Leave optional fields blank to omit them from the URL. |
| `schema.enum` or `type: boolean` | A list of allowed values |
| `requestBody.content.application/json` | Editable JSON. The initial value is `{}` if you omit the example. |
| `responses` | A description and sample JSON for each status. The status selector appears only if you define multiple responses. |

Tora looks for an initial value in `example`, the first `value` in `examples`, then `schema.example`. For path and query parameters, it also checks `schema.default` as a last resort. Generated requests omit `servers`, headers and cookies. If you publish the source in a code block as shown below, readers can see the entire specification. Include only public values.

## Fix build errors {#errors}

| Error message | What to change |
| --- | --- |
| `missing parameter project` | Declare `name: project` and `in: path` on the path or operation that uses `{project}`. |
| `unsupported parameter type` | Use `string`, `integer`, `number` or `boolean` for path and query parameters. |
| `expected a JSON body on a supported method` | Declare `application/json` for the body. Omit request bodies on GET and HEAD. |
| `missing responses` | Add at least one response to the operation and a `description` for each status. |
| `expected a local $ref` | Move the referenced object into the same specification and link to it with `#/components/…`. |

With JavaScript disabled, readers see the default code samples in all three languages and all responses. To place a fixed request example at a specific point in the text, [import an OpenAPI specification](./extensions.md#openapi).

## Sample specification {#spec}

Tora builds the preview on this page from the following file. Edit the example data and rebuild the docs to update the code and responses together.

:::snippet ./snippets/api-demo.yml

## Try it {#try}

1. Edit `title` in **Request body**. Check that the cURL, JavaScript and Python tabs all reflect the change. **Copy code** copies just the active tab.
2. Under **Mock response**, select `201` to see the new note, `404` for a missing project or `422` for a missing title.
3. Delete the closing brace in the JSON. The code disappears and the copy button becomes unavailable. Choose **Reset** to restore the initial values and response status.
