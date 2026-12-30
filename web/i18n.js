// The same locale selection is used by static HTML and browser enhancements.
// Keep each feature's strings beside its controls so optional bundles stay small.
export function localize(lang) {
  const locale = lang?.split('-')[0].toLowerCase()
  if (locale === 'ko' || locale === 'und') return (ko) => ko
  if (locale === 'ja') return (_ko, en, ja = en) => ja
  return (_ko, en) => en
}

// Page chrome is rendered once at build time, including no-script and offline pages.
const japanese = {
  Language: '言語',
  Edition: 'バージョン',
  Documentation: 'ドキュメント一覧',
  'On this page': 'このページの内容',
  Projects: 'プロジェクト',
  Search: '検索',
  'Saved pages': '保存したページ',
  Theme: 'テーマ',
  Close: '閉じる',
  'More options': 'その他',
  Breadcrumb: 'パンくずリスト',
  System: 'システム設定に従う',
  Light: 'ライト',
  Dark: 'ダーク',
  Next: '次のページ',
  Previous: '前のページ',
  'Edit this page': 'このページの編集を提案',
  'Page history': '変更履歴',
  'Report an issue': '問題を報告',
  'Skip to content': '本文へスキップ',
  'Find in this page': 'ページ内を検索',
  'Copy page link': 'ページのリンクをコピー',
  'Save page': 'ページを保存',
  'Adjacent pages': '前後のページ',
}

export function translator(lang) {
  const t = localize(lang)
  return (ko, en, ja = Object.hasOwn(japanese, en) ? japanese[en] : en) => t(ko, en, ja)
}
