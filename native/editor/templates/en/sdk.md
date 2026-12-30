# Run your first example

Print the unfinished tasks using only standard language features.

:::choice example required
::case js
```js title="tasks.js"
const tasks = [{ title: 'Draft', done: true }, { title: 'Review', done: false }]
for (const task of tasks) {
  if (!task.done) console.log(task.title)
}
```

Run this snippet in your browser’s developer console.
::case py
```python title="tasks.py"
tasks = [("Draft", True), ("Review", False)]
for title, done in tasks:
    if not done:
        print(title)
```

```sh
python tasks.py
```
:::

## Expected output {#output}

```text
Review
```
