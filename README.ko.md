<h1>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="design/brand/tora-logo-reverse.svg">
    <img src="design/brand/tora-logo.svg" width="176" alt="Tora">
  </picture>
</h1>

[English](README.md) · [한국어](README.ko.md) · [日本語](README.ja.md)

Tora(Toramaki)는 Markdown을 검색 가능한 정적 사이트와 오프라인 설명서로 만듭니다. 설정은 `tora.yml`, 문서는 `docs/`에 둡니다. Rust CLI, 웹 편집기, 데스크톱 앱에서 같은 원본과 컴파일러를 씁니다.

[사용 안내서](https://tora.kiba.red/docs/) · [웹 편집기](https://tora.kiba.red/studio/) · [다운로드](https://tora.kiba.red/downloads/) · [활용 사례](https://tora.kiba.red/showcase/)

![Tora 웹사이트](media/home-ko.png)

## 첫 프로젝트

[0.15.0 릴리스](https://github.com/kibalab/Tora/releases/tag/v0.15.0)에서 운영체제에 맞는 CLI를 받으세요. `SHA256SUMS`를 대조하고 압축을 푼 폴더를 PATH에 추가합니다. Rust가 설치되어 있으면 저장소 루트에서 `cargo install --locked --path native/cli`로 설치할 수 있습니다.

```sh
tora create manual --title "게임 안내서" --template game --locale ko
cd manual
tora dev
```

표시된 주소를 열고 `docs/index.md`를 수정한 뒤 저장하세요. 미리보기는 Ctrl+C로 종료합니다. 브라우저에서 수정하려면 `tora edit`을 사용하세요.

```sh
tora check
tora build
tora build --target help --out offline
```

웹 서버에는 `dist/`의 내용을 올리고, 오프라인에서는 `offline/index.html`을 엽니다. 원본을 Git에 보관하면 [GitHub Pages](examples/workflows/pages.yml)나 [Jenkins](examples/workflows/Jenkinsfile)로 자동 빌드할 수 있습니다.

## 활용 사례

- [게임 플러그인 명령어와 권한](https://tora.kiba.red/docs/extensions/#catalog)
- [앱 설치 조건](https://tora.kiba.red/docs/choices/)과 [설명서 동봉](https://tora.kiba.red/docs/apps/)
- [소스 코드 예제](https://tora.kiba.red/docs/snippets/)와 [API 문서 자동 생성](https://tora.kiba.red/docs/reference/)
- [직접 조작하는 문서 블록](https://tora.kiba.red/docs/components/)과 [다이어그램](https://tora.kiba.red/docs/diagrams/)

0.15.0은 공개 베타입니다. [변경 이력](CHANGELOG.md) · [기여 안내](CONTRIBUTING.md) · [보안 제보](SECURITY.md) · [MIT 라이선스](LICENSE) · [재배포 안내](NOTICE.md)
