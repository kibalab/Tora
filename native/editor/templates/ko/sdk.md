# 첫 번째 코드 실행

다음 예제는 외부 패키지 없이 작업 목록에서 완료하지 않은 제목을 출력합니다.

:::choice example required
::case js
```js title="tasks.js"
const tasks = [{ title: 'Draft', done: true }, { title: 'Review', done: false }]
for (const task of tasks) {
  if (!task.done) console.log(task.title)
}
```

이 코드는 브라우저 개발자 도구의 콘솔에서 실행할 수 있습니다.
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

## 예상 결과 {#output}

```text
Review
```
